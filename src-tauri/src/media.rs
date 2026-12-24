//! Kontrol media sistem: MPRIS di Linux, SMTC di Windows, dan notifikasi
//! pemutar di Android.

use sonara_core::model::Track;
use tauri::{AppHandle, Runtime};

#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(target_os = "android", allow(dead_code))] // Toggle dan SeekBy hanya dikirim desktop
pub enum Control {
    Play,
    Pause,
    Toggle,
    Next,
    Previous,
    Stop,
    Seek(f64),
    SeekBy(f64),
}

pub struct NowPlaying<'a> {
    pub track: Option<&'a Track>,
    pub playing: bool,
    pub position: f64,
    pub duration: f64,
}

#[cfg(desktop)]
mod imp {
    use std::sync::{Mutex, PoisonError};
    use std::time::Duration;

    use souvlaki::{
        MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition,
        PlatformConfig, SeekDirection,
    };

    use super::*;

    pub struct Media {
        controls: Mutex<Option<MediaControls>>,
        shown: Mutex<Option<String>>,
    }

    impl Media {
        pub fn new<R: Runtime>(
            app: &AppHandle<R>,
            on_control: impl Fn(Control) + Send + Sync + 'static,
        ) -> Self {
            let controls = attach(app, on_control);
            Self {
                controls: Mutex::new(controls),
                shown: Mutex::new(None),
            }
        }

        pub fn update(&self, now: &NowPlaying<'_>) {
            let mut guard = self.controls.lock().unwrap_or_else(PoisonError::into_inner);
            let Some(controls) = guard.as_mut() else {
                return;
            };
            let Some(track) = now.track else {
                let _ = controls.set_playback(MediaPlayback::Stopped);
                return;
            };
            // Metadata cukup dikirim saat lagunya atau durasinya berubah.
            let id = format!("{}:{:.0}", track.key(), now.duration);
            let mut shown = self.shown.lock().unwrap_or_else(PoisonError::into_inner);
            if shown.as_ref() != Some(&id) {
                let artist = track.artist_line();
                let cover = track.artwork.as_deref().filter(|u| u.starts_with("https:"));
                let sent = controls.set_metadata(MediaMetadata {
                    title: Some(&track.title),
                    artist: Some(&artist),
                    album: track.album.as_ref().map(|a| a.name.as_str()),
                    cover_url: cover,
                    duration: Some(Duration::from_secs_f64(now.duration.max(0.0))),
                });
                if let Err(e) = sent {
                    log::debug!("metadata media ditolak: {e:?}");
                }
                *shown = Some(id);
            }
            let progress = Some(MediaPosition(Duration::from_secs_f64(
                now.position.max(0.0),
            )));
            let _ = controls.set_playback(if now.playing {
                MediaPlayback::Playing { progress }
            } else {
                MediaPlayback::Paused { progress }
            });
        }
    }

    fn attach<R: Runtime>(
        app: &AppHandle<R>,
        on_control: impl Fn(Control) + Send + Sync + 'static,
    ) -> Option<MediaControls> {
        #[cfg(windows)]
        let hwnd = {
            use tauri::Manager;
            Some(app.get_webview_window("main")?.hwnd().ok()?.0.cast())
        };
        #[cfg(not(windows))]
        let hwnd = {
            let _ = app;
            None
        };
        let config = PlatformConfig {
            display_name: "Sonara",
            dbus_name: "sonara",
            hwnd,
        };
        let mut controls = MediaControls::new(config)
            .inspect_err(|e| log::warn!("kontrol media tidak tersedia: {e:?}"))
            .ok()?;
        controls
            .attach(move |event| {
                let secs = |d: SeekDirection, by: f64| match d {
                    SeekDirection::Forward => by,
                    SeekDirection::Backward => -by,
                };
                on_control(match event {
                    MediaControlEvent::Play => Control::Play,
                    MediaControlEvent::Pause => Control::Pause,
                    MediaControlEvent::Toggle => Control::Toggle,
                    MediaControlEvent::Next => Control::Next,
                    MediaControlEvent::Previous => Control::Previous,
                    MediaControlEvent::Stop => Control::Stop,
                    MediaControlEvent::Seek(d) => Control::SeekBy(secs(d, 10.0)),
                    MediaControlEvent::SeekBy(d, by) => Control::SeekBy(secs(d, by.as_secs_f64())),
                    MediaControlEvent::SetPosition(p) => Control::Seek(p.0.as_secs_f64()),
                    _ => return,
                });
            })
            .inspect_err(|e| log::warn!("kontrol media gagal dipasang: {e:?}"))
            .ok()?;
        Some(controls)
    }
}

#[cfg(target_os = "android")]
mod imp {
    use std::sync::mpsc::{Sender, channel};

    use tauri_plugin_media_session::{Action, MediaSessionExt, Update};

    use super::*;

    pub struct Media {
        tx: Sender<Update>,
    }

    impl Media {
        pub fn new<R: Runtime>(
            app: &AppHandle<R>,
            on_control: impl Fn(Control) + Send + Sync + 'static,
        ) -> Self {
            let listening = app.media_session().listen(move |action| {
                on_control(match action {
                    Action::Play => Control::Play,
                    Action::Pause => Control::Pause,
                    Action::Next => Control::Next,
                    Action::Previous => Control::Previous,
                    Action::Stop => Control::Stop,
                    Action::Seek { position } => Control::Seek(position),
                });
            });
            if let Err(e) = listening {
                log::error!("kontrol media Android gagal dipasang: {e}");
            }
            // Panggilan ke Kotlin menunggu jawaban, dan perintah antarmuka
            // berjalan di utas utama. Utas terpisah mencegah keduanya saling tunggu.
            let (tx, rx) = channel::<Update>();
            let app = app.clone();
            std::thread::spawn(move || {
                while let Ok(mut update) = rx.recv() {
                    while let Ok(newer) = rx.try_recv() {
                        update = newer;
                    }
                    if let Err(e) = app.media_session().update(update) {
                        log::warn!("notifikasi pemutar gagal diperbarui: {e}");
                    }
                }
            });
            Self { tx }
        }

        pub fn update(&self, now: &NowPlaying<'_>) {
            let _ = self.tx.send(Update {
                active: now.track.is_some(),
                playing: now.playing,
                title: now.track.map(|t| t.title.clone()).unwrap_or_default(),
                artist: now.track.map(Track::artist_line).unwrap_or_default(),
                album: now
                    .track
                    .and_then(|t| t.album.as_ref())
                    .map(|a| a.name.clone())
                    .unwrap_or_default(),
                artwork: now.track.and_then(|t| t.artwork.clone()),
                position: now.position,
                duration: now.duration,
            });
        }
    }
}

pub use imp::Media;
