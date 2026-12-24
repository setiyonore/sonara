use std::path::{Path, PathBuf};

use lofty::file::{AudioFile, TaggedFileExt};
use lofty::picture::PictureType;
use lofty::tag::{Accessor, ItemKey};
use walkdir::WalkDir;

use crate::model::{Link, Source, Track};

/// Ekstensi yang bisa didekode mesin audio.
pub const EXTENSIONS: [&str; 8] = ["mp3", "flac", "m4a", "mp4", "aac", "ogg", "oga", "wav"];

const COVER_NAMES: [&str; 4] = ["cover", "folder", "front", "album"];

/// Benar kalau ekstensi berkasnya didukung mesin audio.
pub fn is_supported(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| EXTENSIONS.contains(&e.to_lowercase().as_str()))
}

/// Mencari berkas audio di dalam folder. Folder tersembunyi dilewati, dan
/// tautan simbolik tidak diikuti supaya tidak berputar tanpa akhir.
pub fn find_files(root: &Path) -> Vec<PathBuf> {
    WalkDir::new(root)
        .into_iter()
        .filter_entry(|e| {
            e.depth() == 0 || !e.file_name().to_str().is_some_and(|n| n.starts_with('.'))
        })
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_file() && is_supported(e.path()))
        .map(|e| e.into_path())
        .collect()
}

/// Membaca tag satu berkas. Berkas tanpa tag tetap dimuat dengan nama berkasnya.
pub fn read_track(path: &Path) -> Track {
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("?")
        .to_string();
    let id = path.to_string_lossy().into_owned();
    let mut track = Track {
        source: Source::Local,
        artwork: Some(format!("art:{id}")),
        id,
        title: stem,
        artists: vec![],
        album: None,
        duration_ms: 0,
        explicit: false,
    };
    let Ok(file) = lofty::read_from_path(path) else {
        return track;
    };
    track.duration_ms = file.properties().duration().as_millis() as u64;
    let Some(tag) = file.primary_tag().or_else(|| file.first_tag()) else {
        return track;
    };
    let filled = |s: Option<std::borrow::Cow<'_, str>>| {
        s.map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
    };
    if let Some(title) = filled(tag.title()) {
        track.title = title;
    }
    if let Some(name) = filled(tag.artist()) {
        track.artists = vec![Link { name, id: None }];
    }
    track.album = filled(tag.album()).map(|name| Link { name, id: None });
    track
}

/// Penguatan ReplayGain dalam dB, kalau ada di tag.
pub fn replay_gain(path: &Path) -> Option<f32> {
    let file = lofty::read_from_path(path).ok()?;
    let tag = file.primary_tag().or_else(|| file.first_tag())?;
    let raw = tag.get_string(ItemKey::ReplayGainTrackGain)?;
    raw.trim_end_matches(|c: char| c.is_alphabetic() || c.is_whitespace())
        .trim()
        .parse()
        .ok()
}

/// Lirik yang tertanam di tag, atau berkas `.lrc` di sebelahnya.
pub fn embedded_lyrics(path: &Path) -> Option<String> {
    if let Ok(text) = std::fs::read_to_string(path.with_extension("lrc")) {
        return Some(text);
    }
    let file = lofty::read_from_path(path).ok()?;
    let tag = file.primary_tag().or_else(|| file.first_tag())?;
    tag.get_string(ItemKey::Lyrics).map(str::to_string)
}

/// Sampul dari tag atau dari gambar di folder yang sama, beserta tipe MIME-nya.
pub fn cover(path: &Path) -> Option<(Vec<u8>, String)> {
    if let Ok(file) = lofty::read_from_path(path)
        && let Some(tag) = file.primary_tag().or_else(|| file.first_tag())
    {
        let pics = tag.pictures();
        let pic = pics
            .iter()
            .find(|p| p.pic_type() == PictureType::CoverFront)
            .or_else(|| pics.first());
        if let Some(pic) = pic {
            let mime = pic.mime_type().map_or("image/jpeg", |m| m.as_str());
            return Some((pic.data().to_vec(), mime.to_string()));
        }
    }
    let dir = path.parent()?;
    for entry in std::fs::read_dir(dir).ok()?.flatten() {
        let p = entry.path();
        let stem = p
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_lowercase();
        let mime = match p
            .extension()
            .and_then(|e| e.to_str())
            .map(str::to_lowercase)
            .as_deref()
        {
            Some("jpg" | "jpeg") => "image/jpeg",
            Some("png") => "image/png",
            Some("webp") => "image/webp",
            _ => continue,
        };
        if COVER_NAMES.contains(&stem.as_str()) {
            return Some((std::fs::read(&p).ok()?, mime.to_string()));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hanya_menemukan_audio_yang_terlihat() {
        let dir = tempfile::tempdir().unwrap();
        let touch = |p: &str| {
            let p = dir.path().join(p);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, b"x").unwrap();
        };
        for p in ["a.MP3", "sub/b.flac", "catatan.txt", ".sembunyi/c.mp3"] {
            touch(p);
        }
        let mut names: Vec<_> = find_files(dir.path())
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        names.sort();
        assert_eq!(names, ["a.MP3", "b.flac"]);
    }

    #[test]
    fn berkas_rusak_tetap_punya_judul() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("Lagu Rusak.mp3");
        std::fs::write(&p, b"bukan audio").unwrap();
        std::fs::write(dir.path().join("Cover.png"), b"png").unwrap();
        assert_eq!(read_track(&p).title, "Lagu Rusak");
        assert_eq!(cover(&p).unwrap(), (b"png".to_vec(), "image/png".into()));
    }
}
