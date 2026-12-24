//! Perintah yang dipanggil antarmuka. Yang menyentuh jaringan atau disk
//! dijalankan di utas pekerja supaya jendela tidak tersendat.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use serde::Serialize;
use sonara_core::db::{Db, PlaylistInfo};
use sonara_core::local;
use sonara_core::lyrics::{self, Lyrics};
use sonara_core::model::{Card, Source, Track};
use sonara_core::queue::Repeat;
use sonara_core::updater::UpdateInfo;
use tauri::{AppHandle, State};

use crate::error::{Failure, Reply};
use crate::player::{Player, PlayerState, Progress, QueueState};
use crate::settings::Settings;
use crate::sources::Sources;
use crate::updater::{self, InstallOutcome};

#[derive(Clone)]
pub struct Shared {
    pub db: Arc<Db>,
    pub sources: Arc<Sources>,
    pub settings: Arc<Mutex<Settings>>,
    pub player: Arc<Player>,
}

type App<'a> = State<'a, Shared>;

async fn work<T: Send + 'static>(
    shared: &Shared,
    f: impl FnOnce(Shared) -> Reply<T> + Send + 'static,
) -> Reply<T> {
    let shared = shared.clone();
    tauri::async_runtime::spawn_blocking(move || f(shared))
        .await
        .map_err(|e| Failure::new("internal", e))?
}

#[derive(Serialize)]
pub struct AppInfo {
    version: &'static str,
    online: bool,
    mobile: bool,
}

#[tauri::command]
pub fn app_info() -> AppInfo {
    AppInfo {
        version: env!("CARGO_PKG_VERSION"),
        online: cfg!(feature = "youtube"),
        mobile: cfg!(mobile),
    }
}

// Katalog daring

#[cfg(feature = "youtube")]
pub mod catalog {
    use sonara_core::model::Page;
    use sonara_core::ytmusic::SearchFilter;

    use super::*;

    #[tauri::command]
    pub async fn home(app: App<'_>) -> Reply<Page> {
        work(&app, |a| Ok(a.sources.yt()?.home()?)).await
    }

    #[tauri::command]
    pub async fn explore(app: App<'_>) -> Reply<Page> {
        work(&app, |a| Ok(a.sources.yt()?.explore()?)).await
    }

    #[tauri::command]
    pub async fn browse(app: App<'_>, id: String, params: Option<String>) -> Reply<Page> {
        work(&app, move |a| {
            Ok(a.sources.yt()?.browse(&id, params.as_deref())?)
        })
        .await
    }

    #[tauri::command]
    pub async fn more(app: App<'_>, continuation: String) -> Reply<Page> {
        work(&app, move |a| Ok(a.sources.yt()?.more(&continuation)?)).await
    }

    #[tauri::command]
    pub async fn search(app: App<'_>, query: String, filter: SearchFilter) -> Reply<Page> {
        work(&app, move |a| Ok(a.sources.yt()?.search(&query, filter)?)).await
    }

    #[tauri::command]
    pub async fn suggestions(app: App<'_>, input: String) -> Reply<Vec<String>> {
        work(&app, move |a| Ok(a.sources.yt()?.suggestions(&input)?)).await
    }
}

#[cfg(not(feature = "youtube"))]
pub mod catalog {
    use sonara_core::model::Page;

    use super::*;

    macro_rules! disabled {
        ($($name:ident -> $out:ty),*) => { $(
            #[tauri::command]
            pub async fn $name() -> Reply<$out> {
                Err(Failure::new("disabled", "build ini tanpa sumber daring"))
            }
        )* };
    }
    disabled!(home -> Page, explore -> Page, browse -> Page, more -> Page, search -> Page,
        suggestions -> Vec<String>);
}

#[tauri::command]
pub async fn track_lyrics(app: App<'_>, track: Track) -> Reply<Option<Lyrics>> {
    work(&app, move |a| {
        if track.source == Source::Local
            && let Some(raw) = local::embedded_lyrics(track.id.as_ref())
        {
            let lines = lyrics::parse_lrc(&raw);
            return Ok(Some(Lyrics {
                lines,
                plain: raw,
                instrumental: false,
                provider: "tag".into(),
            }));
        }
        Ok(lyrics::fetch(&a.sources.http, &track)?)
    })
    .await
}

// Pemutar

#[tauri::command]
pub fn player_state(app: App<'_>) -> PlayerState {
    app.player.state()
}

#[tauri::command]
pub fn player_progress(app: App<'_>) -> Progress {
    app.player.progress()
}

#[tauri::command]
pub fn player_queue(app: App<'_>) -> QueueState {
    app.player.queue_state()
}

#[tauri::command]
pub fn play(app: App<'_>, tracks: Vec<Track>, start: usize) {
    app.player.play(tracks, start);
}

#[tauri::command]
pub async fn play_radio(app: App<'_>, track: Track) -> Reply<usize> {
    work(&app, move |a| a.player.play_radio(track)).await
}

#[tauri::command]
pub fn enqueue(app: App<'_>, tracks: Vec<Track>, next: bool) {
    app.player.enqueue(tracks, next);
}

#[tauri::command]
pub fn toggle(app: App<'_>) {
    app.player.toggle();
}

#[tauri::command]
pub async fn skip(app: App<'_>) -> Reply<()> {
    work(&app, |a| {
        a.player.skip();
        Ok(())
    })
    .await
}

#[tauri::command]
pub fn previous(app: App<'_>) {
    app.player.previous();
}

#[tauri::command]
pub fn seek(app: App<'_>, to: f64) {
    app.player.seek(to);
}

#[tauri::command]
pub fn set_volume(app: App<'_>, volume: f32) {
    app.player.set_volume(volume);
}

#[tauri::command]
pub fn set_shuffle(app: App<'_>, on: bool) {
    app.player.set_shuffle(on);
}

#[tauri::command]
pub fn set_repeat(app: App<'_>, mode: Repeat) {
    app.player.set_repeat(mode);
}

#[tauri::command]
pub fn set_sleep(app: App<'_>, minutes: Option<u32>) {
    app.player.set_sleep(minutes);
}

#[tauri::command]
pub fn queue_jump(app: App<'_>, uid: u64) {
    app.player.jump(uid);
}

#[tauri::command]
pub fn queue_remove(app: App<'_>, uid: u64) {
    app.player.remove(uid);
}

#[tauri::command]
pub fn queue_move(app: App<'_>, uid: u64, to: usize) {
    app.player.move_to(uid, to);
}

#[tauri::command]
pub fn queue_clear(app: App<'_>) {
    app.player.clear_upcoming();
}

// Pustaka

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Library {
    liked: Vec<Track>,
    playlists: Vec<PlaylistInfo>,
    saved: Vec<Card>,
    local: Vec<Track>,
    recent: Vec<Track>,
    most_played: Vec<Track>,
}

#[tauri::command]
pub async fn library(app: App<'_>) -> Reply<Library> {
    work(&app, |a| {
        Ok(Library {
            liked: a.db.liked()?,
            playlists: a.db.playlists()?,
            saved: a.db.saved()?,
            local: a.db.local()?,
            recent: a.db.recent(50)?,
            most_played: a.db.most_played(20)?,
        })
    })
    .await
}

#[tauri::command]
pub async fn set_liked(app: App<'_>, track: Track, liked: bool) -> Reply<()> {
    work(&app, move |a| {
        a.db.set_liked(&track, liked)?;
        a.player.publish();
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn set_saved(app: App<'_>, card: Card, saved: bool) -> Reply<()> {
    work(&app, move |a| Ok(a.db.set_saved(&card, saved)?)).await
}

#[tauri::command]
pub async fn playlist_create(app: App<'_>, name: String) -> Reply<i64> {
    let name = name.trim().to_string();
    if name.is_empty() {
        return Err(Failure::new("invalid", "nama playlist kosong"));
    }
    work(&app, move |a| Ok(a.db.create_playlist(&name)?)).await
}

#[tauri::command]
pub async fn playlist_rename(app: App<'_>, id: i64, name: String) -> Reply<()> {
    work(&app, move |a| Ok(a.db.rename_playlist(id, name.trim())?)).await
}

#[tauri::command]
pub async fn playlist_delete(app: App<'_>, id: i64) -> Reply<()> {
    work(&app, move |a| Ok(a.db.delete_playlist(id)?)).await
}

#[tauri::command]
pub async fn playlist_tracks(app: App<'_>, id: i64) -> Reply<Vec<Track>> {
    work(&app, move |a| Ok(a.db.playlist_tracks(id)?)).await
}

#[tauri::command]
pub async fn playlist_add(app: App<'_>, id: i64, track: Track) -> Reply<bool> {
    work(&app, move |a| Ok(a.db.add_to_playlist(id, &track)?)).await
}

#[tauri::command]
pub async fn playlist_remove(app: App<'_>, id: i64, track: Track) -> Reply<()> {
    work(&app, move |a| Ok(a.db.remove_from_playlist(id, &track)?)).await
}

#[tauri::command]
pub async fn clear_history(app: App<'_>) -> Reply<()> {
    work(&app, |a| Ok(a.db.clear_history()?)).await
}

/// Memindai folder musik dan mengembalikan jumlah lagu yang ditemukan.
#[tauri::command]
pub async fn scan_local(handle: AppHandle, app: App<'_>) -> Reply<usize> {
    work(&app, move |a| {
        let dirs = music_dirs(&handle, &a)?;
        let tracks: Vec<Track> = dirs
            .iter()
            .flat_map(|d| local::find_files(d))
            .map(|p| local::read_track(&p))
            .collect();
        a.db.replace_local(&tracks)?;
        Ok(tracks.len())
    })
    .await
}

#[cfg(target_os = "android")]
fn music_dirs(handle: &AppHandle, _: &Shared) -> Reply<Vec<PathBuf>> {
    use tauri_plugin_media_session::MediaSessionExt;
    let granted = handle
        .media_session()
        .request_audio_access()
        .map_err(|e| Failure::new("permission", e))?;
    if !granted {
        return Err(Failure::new("permission", "izin membaca audio ditolak"));
    }
    let root = PathBuf::from("/storage/emulated/0");
    Ok(["Music", "Download"]
        .iter()
        .map(|d| root.join(d))
        .filter(|d| d.is_dir())
        .collect())
}

#[cfg(desktop)]
fn music_dirs(handle: &AppHandle, a: &Shared) -> Reply<Vec<PathBuf>> {
    use tauri::Manager;
    let chosen = a
        .settings
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .music_dirs
        .clone();
    if chosen.is_empty() {
        let dir = handle
            .path()
            .audio_dir()
            .map_err(|e| Failure::new("storage", e))?;
        return Ok(vec![dir]);
    }
    Ok(chosen.into_iter().map(PathBuf::from).collect())
}

/// Membuka dialog pemilih folder. `None` kalau dibatalkan.
#[tauri::command]
pub async fn pick_folder(handle: AppHandle, app: App<'_>) -> Reply<Option<String>> {
    work(&app, move |_| {
        #[cfg(desktop)]
        {
            use tauri_plugin_dialog::DialogExt;
            let picked = handle.dialog().file().blocking_pick_folder();
            let path = picked.and_then(|p| p.into_path().ok());
            Ok(path.map(|p| p.to_string_lossy().into_owned()))
        }
        #[cfg(mobile)]
        {
            let _ = handle;
            Ok(None)
        }
    })
    .await
}

// Pengaturan

#[tauri::command]
pub fn get_settings(app: App<'_>) -> Settings {
    app.settings
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

#[tauri::command]
pub async fn save_settings(app: App<'_>, mut settings: Settings) -> Reply<()> {
    work(&app, move |a| {
        let mut current = a.settings.lock().unwrap_or_else(PoisonError::into_inner);
        // Volume diatur lewat perintahnya sendiri, jadi salinan antarmuka bisa basi.
        settings.volume = current.volume;
        if (&settings.language, &settings.region) != (&current.language, &current.region) {
            a.sources.set_locale(&settings.language, &settings.region);
        }
        *current = settings.clone();
        drop(current);
        a.db.set_setting("settings", &settings)?;
        a.player.apply_settings();
        Ok(())
    })
    .await
}

// Pembaruan aplikasi

#[tauri::command]
pub async fn check_update(app: App<'_>) -> Reply<Option<UpdateInfo>> {
    work(&app, |a| updater::check(&a.sources.http)).await
}

#[tauri::command]
pub async fn install_update(
    handle: AppHandle,
    app: App<'_>,
    info: UpdateInfo,
) -> Reply<InstallOutcome> {
    work(&app, move |a| {
        updater::install(&handle, &a.sources.http, &info)
    })
    .await
}

#[tauri::command]
pub fn restart_app(handle: AppHandle) -> Reply<()> {
    updater::restart(&handle)
}

#[tauri::command]
pub fn open_url(handle: AppHandle, url: String) -> Reply<()> {
    updater::open_external(&handle, &url)
}
