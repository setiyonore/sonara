use serde::{Deserialize, Serialize};
use tauri::ipc::{Channel, InvokeResponseBody};
use tauri::plugin::{PluginApi, PluginHandle};
use tauri::{AppHandle, Manager, Runtime};

use crate::{Action, Update};

type PluginResult<T> = Result<T, tauri::plugin::mobile::PluginInvokeError>;

pub struct MediaSession<R: Runtime>(PluginHandle<R>);

#[derive(Serialize)]
struct Listen {
    handler: Channel,
}

#[derive(Serialize)]
struct OpenUrl<'a> {
    url: &'a str,
}

#[derive(Serialize)]
struct InstallApk<'a> {
    path: &'a str,
}

#[derive(Deserialize)]
struct InstallReply {
    launched: bool,
}

#[derive(Deserialize)]
struct Access {
    granted: bool,
}

pub(crate) fn register<R: Runtime>(
    app: &AppHandle<R>,
    api: PluginApi<R, ()>,
) -> Result<(), Box<dyn std::error::Error>> {
    let handle = api.register_android_plugin("dev.sonara.media", "MediaPlugin")?;
    app.manage(MediaSession(handle));
    Ok(())
}

impl<R: Runtime> MediaSession<R> {
    pub fn listen(&self, on_action: impl Fn(Action) + Send + Sync + 'static) -> PluginResult<()> {
        let handler = Channel::new(move |body| {
            if let InvokeResponseBody::Json(json) = body {
                match serde_json::from_str(&json) {
                    Ok(action) => on_action(action),
                    Err(e) => log::warn!("tindakan media tidak dikenali: {e}"),
                }
            }
            Ok(())
        });
        self.0.run_mobile_plugin("listen", Listen { handler })
    }

    pub fn update(&self, update: Update) -> PluginResult<()> {
        self.0.run_mobile_plugin("update", update)
    }

    pub fn open_url(&self, url: &str) -> PluginResult<()> {
        self.0.run_mobile_plugin("openUrl", OpenUrl { url })
    }

    /// Membuka pemasang APK bawaan Android lewat FileProvider. Mengembalikan
    /// `false` kalau pengguna perlu menyalakan izin pemasangan aplikasi dulu.
    pub fn install_apk(&self, path: &str) -> PluginResult<bool> {
        self.0
            .run_mobile_plugin::<InstallReply>("installApk", InstallApk { path })
            .map(|r| r.launched)
    }

    /// Meminta izin membaca berkas audio. Memblokir sampai pengguna menjawab,
    /// jadi jangan dipanggil dari utas utama.
    pub fn request_audio_access(&self) -> PluginResult<bool> {
        self.0
            .run_mobile_plugin::<Access>("requestAudioAccess", ())
            .map(|a| a.granted)
    }
}

pub trait MediaSessionExt<R: Runtime> {
    fn media_session(&self) -> tauri::State<'_, MediaSession<R>>;
}

impl<R: Runtime, T: Manager<R>> MediaSessionExt<R> for T {
    fn media_session(&self) -> tauri::State<'_, MediaSession<R>> {
        self.state()
    }
}
