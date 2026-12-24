//! Pemeriksa pembaruan lewat GitHub Releases.

use serde::{Deserialize, Serialize};

use crate::Result;
use crate::http::Http;

pub const REPO: &str = "setiyonore/sonara";
const USER_AGENT: &str = concat!("Sonara/", env!("CARGO_PKG_VERSION"));

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    LinuxAppImage,
    LinuxDeb,
    LinuxRpm,
    LinuxGeneric,
    Windows,
    Android,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub current: String,
    pub version: String,
    pub notes: String,
    pub published_at: Option<String>,
    pub release_url: String,
    pub asset_name: Option<String>,
    pub asset_url: Option<String>,
    pub asset_size: Option<u64>,
    /// `"self"` (AppImage bisa mengganti diri sendiri lalu restart),
    /// `"installer"` (unduh lalu jalankan pemasang sistem), atau
    /// `"browser"` (buka halaman unduhan di peramban).
    pub mode: String,
}

#[derive(Deserialize)]
struct GhRelease {
    tag_name: String,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    published_at: Option<String>,
    html_url: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<GhAsset>,
}

#[derive(Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
    size: u64,
}

/// Memeriksa rilis terbaru di GitHub. Mengembalikan `Ok(None)` kalau sudah
/// versi terbaru atau belum ada rilis resmi di repositori.
pub fn check(http: &Http, current: &str, platform: Platform) -> Result<Option<UpdateInfo>> {
    let url = format!("https://api.github.com/repos/{REPO}/releases/latest");
    let headers = [
        ("User-Agent", USER_AGENT),
        ("Accept", "application/vnd.github+json"),
    ];
    let Some(rel): Option<GhRelease> = http.get_json(&url, &[], &headers)? else {
        return Ok(None);
    };
    if rel.draft || rel.prerelease {
        return Ok(None);
    }
    let version = rel.tag_name.trim_start_matches(['v', 'V']).to_string();
    if !is_newer(current, &version) {
        return Ok(None);
    }
    let picked = pick_asset(&rel.assets, platform);
    let mode = match (platform, picked) {
        (Platform::LinuxAppImage, Some(_)) => "self",
        (Platform::Android, Some(_)) => "browser",
        (_, Some(_)) => "installer",
        (_, None) => "browser",
    };
    Ok(Some(UpdateInfo {
        current: current.trim_start_matches(['v', 'V']).to_string(),
        version,
        notes: rel.body.unwrap_or_default().trim().to_string(),
        published_at: rel.published_at,
        release_url: rel.html_url,
        asset_name: picked.map(|a| a.name.clone()),
        asset_url: picked.map(|a| a.browser_download_url.clone()),
        asset_size: picked.map(|a| a.size),
        mode: mode.into(),
    }))
}

/// Membandingkan dua versi semver sederhana (`0.1.0` vs `0.2.0` / `v0.2.0-rc.1`).
pub fn is_newer(current: &str, candidate: &str) -> bool {
    let Some((c_nums, c_pre)) = parse_semver(current) else {
        return false;
    };
    let Some((l_nums, l_pre)) = parse_semver(candidate) else {
        return false;
    };
    match l_nums.cmp(&c_nums) {
        std::cmp::Ordering::Greater => true,
        std::cmp::Ordering::Less => false,
        std::cmp::Ordering::Equal => c_pre && !l_pre,
    }
}

fn parse_semver(raw: &str) -> Option<([u64; 3], bool)> {
    let s = raw.trim().trim_start_matches(['v', 'V']);
    let s = s.split('+').next().unwrap_or(s);
    let (core, has_pre) = match s.split_once('-') {
        Some((c, _)) => (c, true),
        None => (s, false),
    };
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    Some(([major, minor, patch], has_pre))
}

fn pick_asset(assets: &[GhAsset], platform: Platform) -> Option<&GhAsset> {
    let find_ext = |exts: &[&str]| -> Option<&GhAsset> {
        for ext in exts {
            if let Some(a) = assets
                .iter()
                .find(|a| a.name.to_ascii_lowercase().ends_with(ext))
            {
                return Some(a);
            }
        }
        None
    };

    match platform {
        Platform::LinuxAppImage => find_ext(&[".appimage"]),
        Platform::LinuxDeb => find_ext(&[".deb", ".appimage"]),
        Platform::LinuxRpm => find_ext(&[".rpm", ".appimage"]),
        Platform::LinuxGeneric => find_ext(&[".appimage", ".deb", ".rpm"]),
        Platform::Windows => find_ext(&["-setup.exe", ".exe", ".msi"]),
        Platform::Android => {
            #[cfg(target_arch = "aarch64")]
            let prefer = ["arm64", "aarch64", "universal"];
            #[cfg(target_arch = "arm")]
            let prefer = ["armeabi", "armv7", "universal"];
            #[cfg(not(any(target_arch = "aarch64", target_arch = "arm")))]
            let prefer = ["universal", "arm64"];

            for hint in prefer {
                if let Some(a) = assets.iter().find(|a| {
                    let low = a.name.to_ascii_lowercase();
                    low.ends_with(".apk") && low.contains(hint)
                }) {
                    return Some(a);
                }
            }
            find_ext(&[".apk"])
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn membandingkan_versi_semver() {
        assert!(is_newer("0.1.0", "0.2.0"));
        assert!(is_newer("0.1.0", "v0.1.1"));
        assert!(is_newer("0.1.0", "1.0.0"));
        assert!(is_newer("0.2.0-rc.1", "0.2.0"));
        assert!(!is_newer("0.2.0", "0.2.0"));
        assert!(!is_newer("0.2.0", "0.1.9"));
        assert!(!is_newer("0.2.0", "0.2.0-rc.1"));
        assert!(!is_newer("0.1.0", "bukan-versi"));
    }

    #[test]
    fn memilih_berkas_sesuai_platform() {
        let assets = vec![
            GhAsset {
                name: "Sonara_0.2.0_amd64.AppImage".into(),
                browser_download_url: "https://example.test/appimage".into(),
                size: 100,
            },
            GhAsset {
                name: "Sonara_0.2.0_amd64.deb".into(),
                browser_download_url: "https://example.test/deb".into(),
                size: 90,
            },
            GhAsset {
                name: "Sonara_0.2.0_x64-setup.exe".into(),
                browser_download_url: "https://example.test/exe".into(),
                size: 80,
            },
            GhAsset {
                name: "sonara-arm64-v8a-release.apk".into(),
                browser_download_url: "https://example.test/apk".into(),
                size: 70,
            },
        ];

        assert_eq!(
            pick_asset(&assets, Platform::LinuxAppImage).unwrap().name,
            "Sonara_0.2.0_amd64.AppImage"
        );
        assert_eq!(
            pick_asset(&assets, Platform::LinuxDeb).unwrap().name,
            "Sonara_0.2.0_amd64.deb"
        );
        assert_eq!(
            pick_asset(&assets, Platform::Windows).unwrap().name,
            "Sonara_0.2.0_x64-setup.exe"
        );
        assert_eq!(
            pick_asset(&assets, Platform::Android).unwrap().name,
            "sonara-arm64-v8a-release.apk"
        );
    }
}
