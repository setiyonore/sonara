//! Plugin Tauri untuk sesi media Android: notifikasi pemutar, tombol headset,
//! fokus audio, dan layanan latar depan supaya musik tidak dihentikan sistem.
//! Di platform lain plugin ini tidak melakukan apa-apa.

use tauri::Runtime;
use tauri::plugin::{Builder, TauriPlugin};

#[cfg(target_os = "android")]
mod android;
#[cfg(target_os = "android")]
pub use android::{MediaSession, MediaSessionExt};

#[derive(Debug, Clone, Copy, PartialEq, serde::Deserialize)]
#[serde(tag = "action", rename_all = "lowercase")]
pub enum Action {
    Play,
    Pause,
    Next,
    Previous,
    Stop,
    Seek { position: f64 },
}

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Update {
    /// `false` menutup notifikasi dan layanan.
    pub active: bool,
    pub playing: bool,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub artwork: Option<String>,
    /// Dalam detik.
    pub position: f64,
    pub duration: f64,
}

pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("media-session")
        .setup(|_app, _api| {
            #[cfg(target_os = "android")]
            android::register(_app, _api)?;
            Ok(())
        })
        .build()
}

#[cfg(test)]
mod tests {
    use super::Action;

    #[test]
    fn tindakan_dari_kotlin_terbaca() {
        let parse = |s: &str| serde_json::from_str::<Action>(s).unwrap();
        assert_eq!(parse(r#"{"action":"play"}"#), Action::Play);
        assert_eq!(
            parse(r#"{"action":"seek","position":12.5}"#),
            Action::Seek { position: 12.5 }
        );
    }
}
