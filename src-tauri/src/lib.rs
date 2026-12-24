mod commands;
mod error;
mod media;
mod player;
mod settings;
mod sources;
mod updater;

use std::sync::{Arc, Mutex};

use sonara_core::db::Db;
use sonara_core::local;
use tauri::http::{Response, StatusCode, header};
use tauri::{Manager, RunEvent};

use commands::Shared;
use player::Player;
use settings::Settings;
use sources::Sources;

/// Sampul lagu lokal: `art://localhost/<path yang di-encode>`.
fn serve_artwork(uri_path: &str) -> Response<Vec<u8>> {
    let path = percent_decode(uri_path.trim_start_matches('/'));
    let found = local::is_supported(path.as_ref())
        .then(|| local::cover(path.as_ref()))
        .flatten();
    let built = match found {
        Some((bytes, mime)) => Response::builder()
            .header(header::CONTENT_TYPE, mime)
            .header(header::CACHE_CONTROL, "max-age=86400")
            .body(bytes),
        None => Response::builder()
            .status(StatusCode::NOT_FOUND)
            .body(vec![]),
    };
    built.unwrap_or_default()
}

fn percent_decode(s: &str) -> String {
    let mut out = Vec::with_capacity(s.len());
    let mut bytes = s.bytes();
    while let Some(b) = bytes.next() {
        let hex = |b: Option<u8>| (b? as char).to_digit(16).map(|d| d as u8);
        if b == b'%' {
            let mut ahead = bytes.clone();
            if let (Some(h), Some(l)) = (hex(ahead.next()), hex(ahead.next())) {
                out.push(h << 4 | l);
                bytes = ahead;
                continue;
            }
        }
        out.push(b);
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default();
    #[cfg(desktop)]
    let builder = builder.plugin(tauri_plugin_single_instance::init(|app, _, _| {
        if let Some(w) = app.get_webview_window("main") {
            let _ = w.unminimize();
            let _ = w.set_focus();
        }
    }));
    builder
        .plugin(
            tauri_plugin_log::Builder::new()
                .level(log::LevelFilter::Warn)
                .level_for("sonara_lib", log::LevelFilter::Info)
                .build(),
        )
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_media_session::init())
        .register_asynchronous_uri_scheme_protocol("art", |_, req, responder| {
            let path = req.uri().path().to_string();
            tauri::async_runtime::spawn_blocking(move || responder.respond(serve_artwork(&path)));
        })
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            let db = Arc::new(Db::open(&dir.join("pustaka.db"))?);
            let stored = db.setting::<Settings>("settings").unwrap_or_else(|e| {
                log::warn!("pengaturan rusak, kembali ke bawaan: {e}");
                None
            });
            let settings = stored.unwrap_or_default();
            let sources = Arc::new(Sources::new(&settings.language, &settings.region));
            let settings = Arc::new(Mutex::new(settings));
            let player = Player::start(
                app.handle().clone(),
                db.clone(),
                sources.clone(),
                settings.clone(),
            )
            .map_err(|e| e.message)?;
            player.attach_media();
            app.manage(Shared {
                db,
                sources,
                settings,
                player,
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::app_info,
            commands::catalog::home,
            commands::catalog::explore,
            commands::catalog::browse,
            commands::catalog::more,
            commands::catalog::search,
            commands::catalog::suggestions,
            commands::track_lyrics,
            commands::player_state,
            commands::player_progress,
            commands::player_queue,
            commands::play,
            commands::play_radio,
            commands::enqueue,
            commands::toggle,
            commands::skip,
            commands::previous,
            commands::seek,
            commands::set_volume,
            commands::set_shuffle,
            commands::set_repeat,
            commands::set_sleep,
            commands::queue_jump,
            commands::queue_remove,
            commands::queue_move,
            commands::queue_clear,
            commands::library,
            commands::set_liked,
            commands::set_saved,
            commands::playlist_create,
            commands::playlist_rename,
            commands::playlist_delete,
            commands::playlist_tracks,
            commands::playlist_add,
            commands::playlist_remove,
            commands::clear_history,
            commands::scan_local,
            commands::pick_folder,
            commands::get_settings,
            commands::save_settings,
            commands::check_update,
            commands::install_update,
            commands::restart_app,
            commands::open_url,
        ])
        .build(tauri::generate_context!())
        .expect("aplikasi gagal dibangun")
        .run(|app, event| {
            if let RunEvent::Exit = event
                && let Some(shared) = app.try_state::<Shared>()
            {
                shared.player.save();
            }
        });
}

#[cfg(test)]
mod tests {
    use super::percent_decode;

    #[test]
    fn path_sampul_dibaca_utuh() {
        assert_eq!(
            percent_decode("%2Fmusik%2FLagu%20%C3%A9.mp3"),
            "/musik/Lagu é.mp3"
        );
        assert_eq!(percent_decode("100%.mp3"), "100%.mp3");
    }
}
