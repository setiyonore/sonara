//! Klien YouTube Music tidak resmi, tanpa akun.
//!
//! Hanya memakai jawaban yang diberikan server secara terbuka: tidak memecahkan
//! signature cipher, tidak membuat PO token, dan tidak menyentuh konten ber-DRM.
//! Pengenal klien pemutar dibaca dari yt-dlp (Unlicense).

mod parse;

use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::http::{Http, Link};
use crate::model::{Page, Track};
use crate::{Error, Result};

const MUSIC: &str = "https://music.youtube.com/youtubei/v1";
const PLAYER: &str = "https://www.youtube.com/youtubei/v1/player?prettyPrint=false";
const VISITOR_ID: &str = "https://www.youtube.com/youtubei/v1/visitor_id?prettyPrint=false";
const WEB_VERSION: &str = "1.20261201.01.00";
const WEB_AGENT: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Safari/537.36";
const PLAYER_AGENT: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 15_7_3) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15";
/// Urutan prioritas format AAC MP4 yang bisa didekode langsung oleh Symphonia.
const AUDIO_ITAGS: [u64; 3] = [140, 141, 139];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SearchFilter {
    All,
    Songs,
    Albums,
    Artists,
    Playlists,
}

impl SearchFilter {
    fn params(self) -> Option<&'static str> {
        Some(match self {
            Self::All => return None,
            Self::Songs => "EgWKAQIIAWoKEAkQBRAKEAMQBA%3D%3D",
            Self::Albums => "EgWKAQIYAWoKEAkQBRAKEAMQBA%3D%3D",
            Self::Artists => "EgWKAQIgAWoKEAkQBRAKEAMQBA%3D%3D",
            Self::Playlists => "EgeKAQQoAEABagoQAxAEEAoQCRAF",
        })
    }
}

/// Alamat audio yang siap diunduh. Berlaku beberapa jam.
#[derive(Debug, Clone)]
pub struct Stream {
    pub link: Link,
    /// Selisih kekerasan suara terhadap patokan YouTube, dalam dB.
    pub loudness_db: f32,
}

pub struct YtMusic {
    http: Http,
    hl: String,
    gl: String,
    visitor: Mutex<Option<String>>,
    /// Pengenal pengunjung khusus klien pemutar (`www.youtube.com/visitor_id`)
    /// agar tidak tercampur dengan visitorData `WEB_REMIX` yang sering memicu
    /// `LOGIN_REQUIRED` di jaringan seluler.
    player_visitor: Mutex<Option<String>>,
}

impl YtMusic {
    pub fn new(http: Http, language: &str, region: &str) -> Self {
        Self {
            http,
            hl: language.into(),
            gl: region.into(),
            visitor: Mutex::new(None),
            player_visitor: Mutex::new(None),
        }
    }

    /// Menghapus pengenal pengunjung pemutar supaya permintaan berikutnya
    /// meminta token baru (berguna setelah galat 403 / penolakan bot).
    pub fn reset_player_visitor(&self) {
        *self
            .player_visitor
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = None;
    }

    fn player_client(&self, visitor: Option<&str>) -> Value {
        let mut client = json!({
            "clientName": "VISIONOS",
            "clientVersion": "1.02",
            "deviceMake": "Apple",
            "deviceModel": "RealityDevice17,1",
            "osName": "visionOS",
            "osVersion": "26.5.23O471",
            "hl": self.hl,
            "gl": self.gl,
        });
        if let Some(v) = visitor {
            client["visitorData"] = v.into();
        }
        client
    }

    fn ensure_player_visitor(&self) -> Result<String> {
        if let Some(v) = self
            .player_visitor
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
        {
            return Ok(v);
        }
        let body = json!({ "context": { "client": self.player_client(None) } });
        let headers = [
            ("User-Agent", PLAYER_AGENT),
            ("X-Youtube-Client-Name", "101"),
            ("X-Youtube-Client-Version", "1.02"),
        ];
        let fresh = self
            .http
            .post_json(VISITOR_ID, &headers, &body)
            .ok()
            .and_then(|res| {
                res.pointer("/responseContext/visitorData")
                    .and_then(Value::as_str)
                    .map(str::to_string)
            });
        let visitor = match fresh {
            Some(v) if !v.is_empty() => v,
            _ => {
                // Fallback ke visitorData WEB_REMIX bila visitor_id gagal.
                if self.visitor().is_none() {
                    let _ = self.suggestions("a");
                }
                self.visitor().unwrap_or_default()
            }
        };
        if !visitor.is_empty() {
            *self
                .player_visitor
                .lock()
                .unwrap_or_else(PoisonError::into_inner) = Some(visitor.clone());
        }
        Ok(visitor)
    }

    fn visitor(&self) -> Option<String> {
        self.visitor
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn call(&self, endpoint: &str, mut body: Value) -> Result<Value> {
        let visitor = self.visitor();
        body["context"] = json!({ "client": {
            "clientName": "WEB_REMIX", "clientVersion": WEB_VERSION,
            "hl": self.hl, "gl": self.gl, "visitorData": visitor,
        }});
        let url = format!("{MUSIC}/{endpoint}?prettyPrint=false");
        let headers = [
            ("User-Agent", WEB_AGENT),
            ("Origin", "https://music.youtube.com"),
        ];
        let res = self.http.post_json(&url, &headers, &body)?;
        if visitor.is_none()
            && let Some(v) = res
                .pointer("/responseContext/visitorData")
                .and_then(Value::as_str)
        {
            *self.visitor.lock().unwrap_or_else(PoisonError::into_inner) = Some(v.to_string());
        }
        Ok(res)
    }

    pub fn home(&self) -> Result<Page> {
        self.browse("FEmusic_home", None)
    }

    pub fn explore(&self) -> Result<Page> {
        self.browse("FEmusic_explore", None)
    }

    /// Membuka halaman apa pun: album, playlist, penyanyi, atau kategori.
    pub fn browse(&self, id: &str, params: Option<&str>) -> Result<Page> {
        let mut body = json!({ "browseId": id });
        if let Some(p) = params {
            body["params"] = p.into();
        }
        let page = parse::page(&self.call("browse", body)?, id);
        if page.shelves.is_empty() {
            return Err(Error::Parse(format!("halaman {id} kosong")));
        }
        Ok(page)
    }

    pub fn more(&self, continuation: &str) -> Result<Page> {
        Ok(parse::page(
            &self.call("browse", json!({ "continuation": continuation }))?,
            "",
        ))
    }

    pub fn search(&self, query: &str, filter: SearchFilter) -> Result<Page> {
        let mut body = json!({ "query": query });
        if let Some(p) = filter.params() {
            body["params"] = p.into();
        }
        Ok(parse::page(&self.call("search", body)?, ""))
    }

    pub fn suggestions(&self, input: &str) -> Result<Vec<String>> {
        Ok(parse::suggestions(&self.call(
            "music/get_search_suggestions",
            json!({ "input": input }),
        )?))
    }

    /// Lagu serupa untuk melanjutkan antrean, tanpa lagu asalnya.
    pub fn radio(&self, video_id: &str) -> Result<Vec<Track>> {
        let mut tracks =
            self.radio_playlist(video_id, &format!("RDAMVM{video_id}"), Some("wAEB"))?;
        if tracks.is_empty() {
            // Beberapa video musik memakai daftar mix standar `RD<id>`.
            tracks = self.radio_playlist(video_id, &format!("RD{video_id}"), None)?;
        }
        let mut seen = std::collections::HashSet::new();
        seen.insert(video_id.to_string());
        tracks.retain(|t| seen.insert(t.id.clone()));
        Ok(tracks)
    }

    fn radio_playlist(
        &self,
        video_id: &str,
        playlist_id: &str,
        params: Option<&str>,
    ) -> Result<Vec<Track>> {
        let mut body = json!({
            "videoId": video_id,
            "playlistId": playlist_id,
            "enablePersistentPlaylistPanel": true,
            "tunerSettingValue": "AUTOMIX_SETTING_NORMAL",
            "isAudioOnly": true,
        });
        if let Some(p) = params {
            body["params"] = p.into();
        }
        Ok(parse::queue(&self.call("next", body)?))
    }

    pub fn stream(&self, video_id: &str) -> Result<Stream> {
        let visitor = self.ensure_player_visitor()?;
        let body = json!({
            "context": { "client": self.player_client((!visitor.is_empty()).then_some(visitor.as_str())) },
            "videoId": video_id,
        });
        let headers = [
            ("User-Agent", PLAYER_AGENT),
            ("X-Goog-Visitor-Id", visitor.as_str()),
            ("X-Youtube-Client-Name", "101"),
            ("X-Youtube-Client-Version", "1.02"),
        ];
        let res = self.http.post_json(PLAYER, &headers, &body)?;
        let status = &res["playabilityStatus"];
        if status["status"] != "OK" {
            // Reset pengenal pengunjung agar percobaan berikutnya memakai token baru.
            self.reset_player_visitor();
            let reason = status["reason"].as_str().unwrap_or("ditolak server");
            return Err(Error::Unplayable(reason.into()));
        }
        let formats = res["streamingData"]["adaptiveFormats"].as_array();
        let format = pick_audio_format(formats.map(Vec::as_slice).unwrap_or(&[]));
        let Some((url, len, loudness_db)) = format else {
            // Kadang server menjawab OK tanpa URL terbuka ketika visitorData
            // mulai dibatasi, jadi tetap segarkan untuk percobaan ulang.
            self.reset_player_visitor();
            return Err(Error::Unplayable("tidak ada audio AAC terbuka".into()));
        };
        Ok(Stream {
            link: Link {
                url,
                len,
                user_agent: PLAYER_AGENT.into(),
            },
            loudness_db,
        })
    }
}

fn pick_audio_format(formats: &[Value]) -> Option<(String, u64, f32)> {
    let extract = |f: &Value| -> Option<(String, u64, f32)> {
        let url = f["url"].as_str()?.to_string();
        let len = f["contentLength"].as_str()?.parse::<u64>().ok()?;
        let loudness = f["loudnessDb"].as_f64().unwrap_or(0.0) as f32;
        Some((url, len, loudness))
    };

    for want in AUDIO_ITAGS {
        if let Some(hit) = formats
            .iter()
            .find(|f| f["itag"].as_u64() == Some(want))
            .and_then(extract)
        {
            return Some(hit);
        }
    }
    formats
        .iter()
        .find(|f| {
            f["mimeType"]
                .as_str()
                .is_some_and(|m| m.starts_with("audio/mp4"))
        })
        .and_then(extract)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memilih_format_audio_mp4_terbaik() {
        let formats = vec![
            json!({ "itag": 139, "mimeType": "audio/mp4; codecs=\"mp4a.40.5\"", "url": "https://a/139", "contentLength": "1000" }),
            json!({ "itag": 251, "mimeType": "audio/webm; codecs=\"opus\"", "url": "https://a/251", "contentLength": "2000" }),
            json!({ "itag": 140, "mimeType": "audio/mp4; codecs=\"mp4a.40.2\"", "url": "https://a/140", "contentLength": "3000", "loudnessDb": -2.5 }),
        ];
        let (url, len, db) = pick_audio_format(&formats).unwrap();
        assert_eq!(url, "https://a/140");
        assert_eq!(len, 3000);
        assert!((db + 2.5).abs() < 1e-5);

        // Bila itag 140 tidak ada, jatuh ke itag 139.
        let fallback = vec![formats[0].clone(), formats[1].clone()];
        let (url, len, _) = pick_audio_format(&fallback).unwrap();
        assert_eq!(url, "https://a/139");
        assert_eq!(len, 1000);
    }
}
