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
const WEB_VERSION: &str = "1.20261201.01.00";
const WEB_AGENT: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Safari/537.36";
const PLAYER_AGENT: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 15_7_3) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15";
/// AAC-LC 128 kbps, satu-satunya format audio YouTube yang didekode utuh.
const ITAG_AAC: u64 = 140;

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
}

impl YtMusic {
    pub fn new(http: Http, language: &str, region: &str) -> Self {
        Self {
            http,
            hl: language.into(),
            gl: region.into(),
            visitor: Mutex::new(None),
        }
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
        if self.visitor().is_none() {
            // Permintaan pertama mengisi pengenal pengunjung yang diminta pemutar.
            self.suggestions("a")?;
        }
        let visitor = self.visitor().unwrap_or_default();
        let body = json!({
            "context": { "client": {
                "clientName": "VISIONOS", "clientVersion": "1.02",
                "deviceMake": "Apple", "deviceModel": "RealityDevice17,1",
                "osName": "visionOS", "osVersion": "26.5.23O471",
                "hl": self.hl, "gl": self.gl, "visitorData": visitor,
            }},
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
            // Pengunjung baru kadang lolos saat yang lama ditolak.
            *self.visitor.lock().unwrap_or_else(PoisonError::into_inner) = None;
            let reason = status["reason"].as_str().unwrap_or("ditolak server");
            return Err(Error::Unplayable(reason.into()));
        }
        let formats = res["streamingData"]["adaptiveFormats"].as_array();
        let format = formats
            .into_iter()
            .flatten()
            .find(|f| f["itag"] == ITAG_AAC && f["url"].is_string())
            .ok_or_else(|| Error::Unplayable("tidak ada audio AAC terbuka".into()))?;
        let len = format["contentLength"]
            .as_str()
            .and_then(|s| s.parse().ok());
        Ok(Stream {
            link: Link {
                url: format["url"].as_str().unwrap_or_default().into(),
                len: len.ok_or_else(|| Error::Parse("ukuran audio tidak ada".into()))?,
                user_agent: PLAYER_AGENT.into(),
            },
            loudness_db: format["loudnessDb"].as_f64().unwrap_or(0.0) as f32,
        })
    }
}
