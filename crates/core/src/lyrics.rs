use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::Result;
use crate::http::Http;
use crate::model::Track;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Word {
    pub ms: u64,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Line {
    pub ms: u64,
    pub text: String,
    /// Terisi kalau liriknya punya waktu per kata.
    pub words: Vec<Word>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Lyrics {
    /// Kosong kalau lirik tidak bertimer.
    pub lines: Vec<Line>,
    pub plain: String,
    pub instrumental: bool,
    pub provider: String,
}

/// Membaca `mm:ss.xx` menjadi milidetik.
fn timestamp(s: &str) -> Option<u64> {
    let (min, sec) = s.trim().split_once(':')?;
    let min: u64 = min.parse().ok()?;
    let sec: f64 = sec.replace(':', ".").parse().ok()?;
    if !(0.0..60.0).contains(&sec) {
        return None;
    }
    Some(min * 60_000 + (sec * 1000.0).round() as u64)
}

/// Memecah `<00:12.30>kata <00:12.80>kata` menjadi kata bertimer.
fn words(text: &str) -> Vec<Word> {
    text.split('<')
        .skip(1)
        .filter_map(|part| {
            let (time, text) = part.split_once('>')?;
            Some(Word {
                ms: timestamp(time)?,
                text: text.to_string(),
            })
        })
        .filter(|w| !w.text.is_empty())
        .collect()
}

/// Mengurai LRC biasa dan LRC per kata. Baris tanpa waktu dilewati.
pub fn parse_lrc(src: &str) -> Vec<Line> {
    let mut offset = 0i64;
    let mut lines = Vec::new();
    for raw in src.lines() {
        let mut rest = raw.trim();
        let mut times = Vec::new();
        while let Some((tag, after)) = rest.strip_prefix('[').and_then(|r| r.split_once(']')) {
            if let Some(ms) = timestamp(tag) {
                times.push(ms);
            } else if let Some(v) = tag.strip_prefix("offset:") {
                offset = v.trim().parse().unwrap_or(0);
            } else {
                break;
            }
            rest = after.trim_start();
        }
        if times.is_empty() {
            continue;
        }
        let words = words(rest);
        let text = if words.is_empty() {
            rest.to_string()
        } else {
            words
                .iter()
                .map(|w| w.text.as_str())
                .collect::<String>()
                .trim()
                .to_string()
        };
        // Baris berulang ditulis sekali dengan beberapa waktu.
        lines.extend(times.into_iter().map(|ms| Line {
            ms,
            text: text.clone(),
            words: words.clone(),
        }));
    }
    // Offset positif berarti lirik muncul lebih awal.
    let shift = |ms: u64| ms.saturating_add_signed(-offset);
    for line in &mut lines {
        line.ms = shift(line.ms);
        line.words.iter_mut().for_each(|w| w.ms = shift(w.ms));
    }
    lines.sort_by_key(|l| l.ms);
    lines
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LrcLibEntry {
    #[serde(default)]
    instrumental: bool,
    plain_lyrics: Option<String>,
    synced_lyrics: Option<String>,
    #[serde(default)]
    duration: f64,
}

impl LrcLibEntry {
    fn into_lyrics(self) -> Lyrics {
        Lyrics {
            lines: self
                .synced_lyrics
                .as_deref()
                .map(parse_lrc)
                .unwrap_or_default(),
            plain: self.plain_lyrics.unwrap_or_default(),
            instrumental: self.instrumental,
            provider: "LRCLIB".into(),
        }
    }
}

const USER_AGENT: &str = concat!("Sonara/", env!("CARGO_PKG_VERSION"));

/// Membuang embel-embel judul seperti "(Official Video)" yang menggagalkan
/// pencarian lirik.
fn clean_title(title: &str) -> String {
    const NOISE: [&str; 9] = [
        "official",
        "video",
        "audio",
        "lyric",
        "lirik",
        "visualizer",
        "remaster",
        "hd",
        "mv",
    ];
    let mut out = title.to_string();
    for (open, close) in [('(', ')'), ('[', ']')] {
        let mut from = 0;
        while let Some(a) = out[from..].find(open).map(|i| i + from) {
            let Some(b) = out[a..].find(close).map(|i| i + a) else {
                break;
            };
            let inner = out[a + 1..b].to_lowercase();
            if inner
                .split(|c: char| !c.is_alphanumeric())
                .any(|w| NOISE.contains(&w))
            {
                out.replace_range(a..=b, "");
            } else {
                from = b + 1;
            }
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Mencari lirik di LRCLIB: kecocokan persis dulu, lalu pencarian longgar
/// dengan selisih durasi paling banyak lima detik.
pub fn fetch(http: &Http, track: &Track) -> Result<Option<Lyrics>> {
    let title = clean_title(&track.title);
    let artist = track.artists.first().map_or("", |a| a.name.as_str());
    let headers = [("User-Agent", USER_AGENT)];
    let secs = Duration::from_millis(track.duration_ms).as_secs();

    if let (Some(album), true) = (&track.album, secs > 0) {
        let duration = secs.to_string();
        let query = [
            ("track_name", title.as_str()),
            ("artist_name", artist),
            ("album_name", album.name.as_str()),
            ("duration", duration.as_str()),
        ];
        let hit: Option<LrcLibEntry> =
            http.get_json("https://lrclib.net/api/get", &query, &headers)?;
        if let Some(e) = hit.filter(|e| e.instrumental || e.synced_lyrics.is_some()) {
            return Ok(Some(e.into_lyrics()));
        }
    }

    let query = [("track_name", title.as_str()), ("artist_name", artist)];
    let found: Vec<LrcLibEntry> = http
        .get_json("https://lrclib.net/api/search", &query, &headers)?
        .unwrap_or_default();
    let gap = |e: &LrcLibEntry| {
        if secs == 0 {
            0.0
        } else {
            (e.duration - secs as f64).abs()
        }
    };
    let best = found
        .into_iter()
        .filter(|e| gap(e) <= 5.0)
        .filter(|e| e.instrumental || e.synced_lyrics.is_some() || e.plain_lyrics.is_some())
        .min_by(|a, b| {
            (a.synced_lyrics.is_none(), gap(a))
                .partial_cmp(&(b.synced_lyrics.is_none(), gap(b)))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
    Ok(best.map(LrcLibEntry::into_lyrics))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mengurai_lrc_dengan_baris_berulang_dan_offset() {
        let lines = parse_lrc(
            "[ar:X]\n[offset:500]\n[00:10.50][01:00.00]Reff\n[00:05.00] Awal\nbukan lirik",
        );
        let got: Vec<_> = lines.iter().map(|l| (l.ms, l.text.as_str())).collect();
        assert_eq!(got, [(4_500, "Awal"), (10_000, "Reff"), (59_500, "Reff")]);
    }

    #[test]
    fn mengurai_waktu_per_kata() {
        let lines = parse_lrc("[00:12.00]<00:12.00>Halo <00:12.50>dunia");
        assert_eq!(lines[0].text, "Halo dunia");
        assert_eq!(
            lines[0].words[1],
            Word {
                ms: 12_500,
                text: "dunia".into()
            }
        );
    }

    #[test]
    fn waktu_tidak_sah_dilewati() {
        assert!(parse_lrc("[99]x\n[00:75.00]y\n[aa:bb]z\n[").is_empty());
    }

    #[test]
    fn judul_dibersihkan_tanpa_merusak_bagian_penting() {
        assert_eq!(clean_title("Lagu (Official Music Video) [HD]"), "Lagu");
        assert_eq!(
            clean_title("Lagu (feat. Seseorang)"),
            "Lagu (feat. Seseorang)"
        );
        assert_eq!(clean_title("Lagu (belum tutup"), "Lagu (belum tutup");
    }
}
