//! Pemeriksaan, pengunduhan, dan pemasangan pembaruan aplikasi.

use std::path::Path;
#[cfg(target_os = "linux")]
use std::path::PathBuf;
#[cfg(not(target_os = "android"))]
use std::process::Command;

use serde::Serialize;
use sonara_core::http::Http;
use sonara_core::updater::{self, Platform, UpdateInfo};
use tauri::{AppHandle, Emitter, Manager};

use crate::error::{Failure, Reply};

const USER_AGENT: &str = concat!("Sonara/", env!("CARGO_PKG_VERSION"));

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateProgress {
    pub downloaded: u64,
    pub total: Option<u64>,
    pub stage: &'static str,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallOutcome {
    /// `"restart"` (AppImage siap dimulai ulang),
    /// `"installer"` (pemasang sudah dibuka),
    /// `"permission"` (Android: izin pasang aplikasi perlu diaktifkan dulu),
    /// `"downloaded"` (berkas tersimpan di folder Unduhan),
    /// `"browser"` (halaman rilis dibuka di peramban).
    pub action: &'static str,
    pub path: Option<String>,
}

pub fn detect_platform() -> Platform {
    #[cfg(target_os = "windows")]
    {
        Platform::Windows
    }
    #[cfg(target_os = "android")]
    {
        Platform::Android
    }
    #[cfg(target_os = "linux")]
    {
        if std::env::var_os("APPIMAGE").is_some() {
            Platform::LinuxAppImage
        } else if Path::new("/etc/debian_version").exists() {
            Platform::LinuxDeb
        } else if Path::new("/etc/redhat-release").exists()
            || Path::new("/etc/SuSE-release").exists()
        {
            Platform::LinuxRpm
        } else {
            Platform::LinuxGeneric
        }
    }
    #[cfg(not(any(target_os = "windows", target_os = "android", target_os = "linux")))]
    {
        Platform::LinuxGeneric
    }
}

pub fn check(http: &Http) -> Reply<Option<UpdateInfo>> {
    Ok(updater::check(
        http,
        env!("CARGO_PKG_VERSION"),
        detect_platform(),
    )?)
}

pub fn install(handle: &AppHandle, http: &Http, info: &UpdateInfo) -> Reply<InstallOutcome> {
    let url = match info.asset_url.as_deref() {
        Some(u) if info.mode != "browser" => u,
        other => {
            let target = other.unwrap_or(&info.release_url);
            open_external(handle, target)?;
            return Ok(InstallOutcome {
                action: "browser",
                path: None,
            });
        }
    };

    let emit = |downloaded: u64, total: Option<u64>, stage: &'static str| {
        let _ = handle.emit(
            "update-progress",
            UpdateProgress {
                downloaded,
                total,
                stage,
            },
        );
    };
    let headers = [("User-Agent", USER_AGENT)];

    #[cfg(target_os = "linux")]
    if info.mode == "self"
        && let Some(appimage) = std::env::var_os("APPIMAGE").map(PathBuf::from)
    {
        let parent = appimage.parent().unwrap_or_else(|| Path::new("."));
        let staged = parent.join(".sonara-update.AppImage");
        let size = http.download(url, &headers, &staged, |d, t| {
            emit(d, t.or(info.asset_size), "downloading");
        })?;
        emit(size, Some(size), "installing");
        set_executable(&staged)?;
        if std::fs::rename(&staged, &appimage).is_err() {
            std::fs::copy(&staged, &appimage).map_err(|e| Failure::new("storage", e))?;
            let _ = std::fs::remove_file(&staged);
            set_executable(&appimage)?;
        }
        emit(size, Some(size), "ready");
        return Ok(InstallOutcome {
            action: "restart",
            path: Some(appimage.to_string_lossy().into_owned()),
        });
    }

    #[cfg(target_os = "android")]
    let dir = handle
        .path()
        .app_cache_dir()
        .map_err(|e| Failure::new("storage", e))?;
    #[cfg(not(target_os = "android"))]
    let dir = handle
        .path()
        .download_dir()
        .or_else(|_| handle.path().app_cache_dir())
        .map_err(|e| Failure::new("storage", e))?;
    let name = sanitize_filename(info.asset_name.as_deref().unwrap_or("sonara-update.bin"));
    let dest = dir.join(name);

    // Kalau berkas dengan ukuran persis sama sudah ada di cache (misalnya baru
    // kembali dari layar izin pemasangan Android), langsung pasang tanpa unduh ulang.
    let cached = info
        .asset_size
        .filter(|&expected| {
            std::fs::metadata(&dest)
                .map(|m| m.len() == expected)
                .unwrap_or(false)
        })
        .is_some();

    let size = if cached {
        let len = info.asset_size.unwrap_or(0);
        emit(len, Some(len), "installing");
        len
    } else {
        let downloaded = http.download(url, &headers, &dest, |d, t| {
            emit(d, t.or(info.asset_size), "downloading");
        })?;
        emit(downloaded, Some(downloaded), "installing");
        downloaded
    };

    #[cfg(target_os = "android")]
    {
        use tauri_plugin_media_session::MediaSessionExt;
        let path_str = dest.to_string_lossy().into_owned();
        let launched = handle
            .media_session()
            .install_apk(&path_str)
            .map_err(|e| Failure::new("internal", e))?;
        emit(size, Some(size), "ready");
        Ok(InstallOutcome {
            action: if launched { "installer" } else { "permission" },
            path: Some(path_str),
        })
    }

    #[cfg(not(target_os = "android"))]
    {
        let launched = launch_installer(&dest);
        emit(size, Some(size), "ready");
        Ok(InstallOutcome {
            action: if launched { "installer" } else { "downloaded" },
            path: Some(dest.to_string_lossy().into_owned()),
        })
    }
}

pub fn restart(handle: &AppHandle) -> Reply<()> {
    #[cfg(target_os = "linux")]
    if let Some(appimage) = std::env::var_os("APPIMAGE") {
        Command::new(appimage)
            .spawn()
            .map_err(|e| Failure::new("internal", e))?;
        handle.exit(0);
        return Ok(());
    }
    handle.restart();
}

pub fn open_external(handle: &AppHandle, url: &str) -> Reply<()> {
    if !url.starts_with("https://") {
        return Err(Failure::new("invalid", "tautan harus memakai HTTPS"));
    }
    #[cfg(target_os = "android")]
    {
        use tauri_plugin_media_session::MediaSessionExt;
        handle
            .media_session()
            .open_url(url)
            .map_err(|e| Failure::new("internal", e))?;
    }
    #[cfg(target_os = "linux")]
    {
        let _ = handle;
        Command::new("xdg-open")
            .arg(url)
            .spawn()
            .map_err(|e| Failure::new("internal", e))?;
    }
    #[cfg(target_os = "windows")]
    {
        let _ = handle;
        Command::new("cmd")
            .args(["/C", "start", "", url])
            .spawn()
            .map_err(|e| Failure::new("internal", e))?;
    }
    #[cfg(not(any(target_os = "android", target_os = "linux", target_os = "windows")))]
    {
        let _ = handle;
    }
    Ok(())
}

#[cfg(all(unix, not(target_os = "android")))]
fn set_executable(path: &Path) -> Reply<()> {
    use std::os::unix::fs::PermissionsExt;
    let mut perms = std::fs::metadata(path)
        .map_err(|e| Failure::new("storage", e))?
        .permissions();
    perms.set_mode(0o755);
    std::fs::set_permissions(path, perms).map_err(|e| Failure::new("storage", e))
}

#[cfg(not(target_os = "android"))]
fn launch_installer(path: &Path) -> bool {
    let lower = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();

    #[cfg(target_os = "windows")]
    {
        if lower.ends_with(".msi") {
            Command::new("msiexec").arg("/i").arg(path).spawn().is_ok()
        } else {
            Command::new(path).spawn().is_ok()
        }
    }

    #[cfg(target_os = "linux")]
    {
        if lower.ends_with(".appimage") {
            let _ = set_executable(path);
            Command::new(path).spawn().is_ok()
        } else {
            Command::new("xdg-open").arg(path).spawn().is_ok()
        }
    }

    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        let _ = (path, lower);
        false
    }
}

fn sanitize_filename(raw: &str) -> String {
    let base = Path::new(raw)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("sonara-update.bin");
    let clean: String = base
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        .collect();
    if clean.is_empty() || clean.starts_with('.') {
        "sonara-update.bin".into()
    } else {
        clean
    }
}
