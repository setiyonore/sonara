//! Sumber daring. Tanpa fitur `youtube`, setiap permintaan ditolak dengan rapi
//! dan aplikasi tetap berfungsi sebagai pemutar berkas lokal.

use sonara_core::http::{Http, RemoteFile};
use sonara_core::model::Track;

use crate::error::Reply;

#[cfg(feature = "youtube")]
mod imp {
    use std::sync::{Arc, Mutex, PoisonError};

    use sonara_core::http::Renew;
    use sonara_core::ytmusic::YtMusic;

    use super::*;

    pub struct Sources {
        pub http: Http,
        yt: Mutex<Arc<YtMusic>>,
    }

    impl Sources {
        pub fn new(language: &str, region: &str) -> Self {
            let http = Http::new();
            let yt = Mutex::new(Arc::new(YtMusic::new(http.clone(), language, region)));
            Self { http, yt }
        }

        pub fn set_locale(&self, language: &str, region: &str) {
            let fresh = Arc::new(YtMusic::new(self.http.clone(), language, region));
            *self.yt.lock().unwrap_or_else(PoisonError::into_inner) = fresh;
        }

        pub fn yt(&self) -> Reply<Arc<YtMusic>> {
            Ok(self
                .yt
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone())
        }

        pub fn open_stream(&self, id: &str) -> Reply<(RemoteFile, f32)> {
            let yt = self.yt()?;
            // Coba hingga 3 kali; tiap kegagalan menyegarkan `player_visitor`
            // baru dari `www.youtube.com/visitor_id`.
            let s = yt.stream(id).or_else(|_| yt.stream(id)).or_else(|_| {
                std::thread::sleep(std::time::Duration::from_millis(250));
                yt.reset_player_visitor();
                yt.stream(id)
            })?;
            let id = id.to_string();
            let renew: Renew = Box::new(move || {
                yt.reset_player_visitor();
                Ok(yt.stream(&id)?.link)
            });
            Ok((
                RemoteFile::open(self.http.clone(), s.link, Some(renew)),
                s.loudness_db,
            ))
        }

        pub fn radio(&self, id: &str) -> Reply<Vec<Track>> {
            Ok(self.yt()?.radio(id)?)
        }
    }
}

#[cfg(not(feature = "youtube"))]
mod imp {
    use super::*;
    use crate::error::Failure;

    pub struct Sources {
        pub http: Http,
    }

    fn off<T>() -> Reply<T> {
        Err(Failure::new("disabled", "build ini tanpa sumber daring"))
    }

    impl Sources {
        pub fn new(_: &str, _: &str) -> Self {
            Self { http: Http::new() }
        }
        pub fn set_locale(&self, _: &str, _: &str) {}
        pub fn open_stream(&self, _: &str) -> Reply<(RemoteFile, f32)> {
            off()
        }
        pub fn radio(&self, _: &str) -> Reply<Vec<Track>> {
            off()
        }
    }
}

pub use imp::Sources;
