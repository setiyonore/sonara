use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, OptionalExtension, params};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::Result;
use crate::model::{Card, Track};

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS track (
    key TEXT PRIMARY KEY,
    data TEXT NOT NULL
) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS liked (
    key TEXT PRIMARY KEY REFERENCES track(key),
    at INTEGER NOT NULL
) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS play (
    id INTEGER PRIMARY KEY,
    key TEXT NOT NULL REFERENCES track(key),
    at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS play_key ON play(key);
CREATE TABLE IF NOT EXISTS playlist (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS playlist_track (
    playlist INTEGER NOT NULL REFERENCES playlist(id) ON DELETE CASCADE,
    pos INTEGER NOT NULL,
    key TEXT NOT NULL REFERENCES track(key),
    PRIMARY KEY (playlist, key)
) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS saved (
    id TEXT PRIMARY KEY,
    data TEXT NOT NULL,
    at INTEGER NOT NULL
) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS local (
    key TEXT PRIMARY KEY REFERENCES track(key)
) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS setting (
    name TEXT PRIMARY KEY,
    data TEXT NOT NULL
) WITHOUT ROWID;
PRAGMA user_version = 1;
";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaylistInfo {
    pub id: i64,
    pub name: String,
    pub count: u32,
    pub artwork: Option<String>,
}

/// Pustaka di perangkat: suka, playlist, riwayat, lagu lokal, dan pengaturan.
pub struct Db {
    conn: Mutex<Connection>,
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

fn put_track(conn: &Connection, track: &Track) -> Result<String> {
    let key = track.key();
    conn.prepare_cached(
        "INSERT INTO track VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET data = ?2",
    )?
    .execute(params![key, serde_json::to_string(track)?])?;
    Ok(key)
}

impl Db {
    pub fn open(path: &Path) -> Result<Self> {
        Self::init(Connection::open(path)?)
    }

    pub fn in_memory() -> Result<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(conn: Connection) -> Result<Self> {
        conn.execute_batch(
            "PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL; PRAGMA foreign_keys = ON;",
        )?;
        conn.execute_batch(SCHEMA)?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    fn conn(&self) -> MutexGuard<'_, Connection> {
        self.conn.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn list<T: DeserializeOwned>(&self, sql: &str, args: impl rusqlite::Params) -> Result<Vec<T>> {
        let conn = self.conn();
        let mut stmt = conn.prepare_cached(sql)?;
        let rows = stmt.query_map(args, |r| r.get::<_, String>(0))?;
        rows.map(|r| Ok(serde_json::from_str(&r?)?)).collect()
    }

    // Suka

    pub fn set_liked(&self, track: &Track, liked: bool) -> Result<()> {
        let conn = self.conn();
        let key = put_track(&conn, track)?;
        if liked {
            conn.execute(
                "INSERT OR IGNORE INTO liked VALUES (?1, ?2)",
                params![key, now()],
            )?;
        } else {
            conn.execute("DELETE FROM liked WHERE key = ?1", [key])?;
        }
        Ok(())
    }

    pub fn is_liked(&self, track: &Track) -> Result<bool> {
        Ok(self
            .conn()
            .query_row("SELECT 1 FROM liked WHERE key = ?1", [track.key()], |_| {
                Ok(())
            })
            .optional()?
            .is_some())
    }

    pub fn liked(&self) -> Result<Vec<Track>> {
        self.list(
            "SELECT data FROM liked JOIN track USING (key) ORDER BY at DESC, key",
            [],
        )
    }

    // Riwayat

    pub fn record_play(&self, track: &Track) -> Result<()> {
        let conn = self.conn();
        let key = put_track(&conn, track)?;
        conn.execute(
            "INSERT INTO play (key, at) VALUES (?1, ?2)",
            params![key, now()],
        )?;
        Ok(())
    }

    /// Lagu yang baru diputar, tanpa pengulangan.
    pub fn recent(&self, limit: u32) -> Result<Vec<Track>> {
        self.list(
            "SELECT data FROM (SELECT key, max(id) last FROM play GROUP BY key)
             JOIN track USING (key) ORDER BY last DESC LIMIT ?1",
            [limit],
        )
    }

    pub fn most_played(&self, limit: u32) -> Result<Vec<Track>> {
        self.list(
            "SELECT data FROM (SELECT key, count(*) n, max(id) last FROM play GROUP BY key)
             JOIN track USING (key) WHERE n > 1 ORDER BY n DESC, last DESC LIMIT ?1",
            [limit],
        )
    }

    pub fn clear_history(&self) -> Result<()> {
        self.conn().execute("DELETE FROM play", [])?;
        Ok(())
    }

    // Playlist

    pub fn create_playlist(&self, name: &str) -> Result<i64> {
        let conn = self.conn();
        conn.execute(
            "INSERT INTO playlist (name, at) VALUES (?1, ?2)",
            params![name, now()],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn rename_playlist(&self, id: i64, name: &str) -> Result<()> {
        self.conn().execute(
            "UPDATE playlist SET name = ?2 WHERE id = ?1",
            params![id, name],
        )?;
        Ok(())
    }

    pub fn delete_playlist(&self, id: i64) -> Result<()> {
        self.conn()
            .execute("DELETE FROM playlist WHERE id = ?1", [id])?;
        Ok(())
    }

    pub fn playlists(&self) -> Result<Vec<PlaylistInfo>> {
        let conn = self.conn();
        let mut stmt = conn.prepare_cached(
            "SELECT id, name, (SELECT count(*) FROM playlist_track WHERE playlist = p.id),
                (SELECT json_extract(data, '$.artwork') FROM playlist_track JOIN track USING (key)
                 WHERE playlist = p.id ORDER BY pos LIMIT 1)
             FROM playlist p ORDER BY at DESC, id DESC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(PlaylistInfo {
                id: r.get(0)?,
                name: r.get(1)?,
                count: r.get(2)?,
                artwork: r.get(3)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn playlist_tracks(&self, id: i64) -> Result<Vec<Track>> {
        self.list(
            "SELECT data FROM playlist_track JOIN track USING (key) WHERE playlist = ?1 ORDER BY pos",
            [id],
        )
    }

    /// Menambah lagu ke akhir playlist. `false` kalau sudah ada.
    pub fn add_to_playlist(&self, id: i64, track: &Track) -> Result<bool> {
        let conn = self.conn();
        let key = put_track(&conn, track)?;
        let n = conn.execute(
            "INSERT OR IGNORE INTO playlist_track
             VALUES (?1, (SELECT coalesce(max(pos), 0) + 1 FROM playlist_track WHERE playlist = ?1), ?2)",
            params![id, key],
        )?;
        Ok(n > 0)
    }

    pub fn remove_from_playlist(&self, id: i64, track: &Track) -> Result<()> {
        self.conn().execute(
            "DELETE FROM playlist_track WHERE playlist = ?1 AND key = ?2",
            params![id, track.key()],
        )?;
        Ok(())
    }

    // Album, playlist, dan penyanyi yang disimpan

    pub fn set_saved(&self, card: &Card, saved: bool) -> Result<()> {
        let conn = self.conn();
        if saved {
            conn.execute(
                "INSERT OR REPLACE INTO saved VALUES (?1, ?2, ?3)",
                params![card.id, serde_json::to_string(card)?, now()],
            )?;
        } else {
            conn.execute("DELETE FROM saved WHERE id = ?1", [&card.id])?;
        }
        Ok(())
    }

    pub fn saved(&self) -> Result<Vec<Card>> {
        self.list("SELECT data FROM saved ORDER BY at DESC, id", [])
    }

    // Lagu lokal

    /// Mengganti daftar lagu lokal dengan hasil pindai terbaru.
    pub fn replace_local(&self, tracks: &[Track]) -> Result<()> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        tx.execute("DELETE FROM local", [])?;
        for t in tracks {
            let key = put_track(&tx, t)?;
            tx.prepare_cached("INSERT OR IGNORE INTO local VALUES (?1)")?
                .execute([key])?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn local(&self) -> Result<Vec<Track>> {
        self.list(
            "SELECT data FROM local JOIN track USING (key)
             ORDER BY json_extract(data, '$.title') COLLATE NOCASE",
            [],
        )
    }

    // Pengaturan dan keadaan aplikasi

    pub fn setting<T: DeserializeOwned>(&self, name: &str) -> Result<Option<T>> {
        let raw: Option<String> = self
            .conn()
            .query_row("SELECT data FROM setting WHERE name = ?1", [name], |r| {
                r.get(0)
            })
            .optional()?;
        Ok(raw.map(|s| serde_json::from_str(&s)).transpose()?)
    }

    pub fn set_setting<T: Serialize>(&self, name: &str, value: &T) -> Result<()> {
        self.conn().execute(
            "INSERT OR REPLACE INTO setting VALUES (?1, ?2)",
            params![name, serde_json::to_string(value)?],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Source;

    fn track(id: &str) -> Track {
        Track {
            source: Source::Youtube,
            id: id.into(),
            title: format!("Lagu {id}"),
            artists: vec![],
            album: None,
            duration_ms: 1000,
            artwork: Some(format!("https://x/{id}")),
            explicit: false,
        }
    }

    #[test]
    fn suka_dan_batal_suka() {
        let db = Db::in_memory().unwrap();
        db.set_liked(&track("a"), true).unwrap();
        db.set_liked(&track("a"), true).unwrap();
        assert_eq!(db.liked().unwrap(), [track("a")]);
        db.set_liked(&track("a"), false).unwrap();
        assert!(!db.is_liked(&track("a")).unwrap());
    }

    #[test]
    fn riwayat_tidak_berulang_dan_terbaru_di_depan() {
        let db = Db::in_memory().unwrap();
        for id in ["a", "b", "a", "c"] {
            db.record_play(&track(id)).unwrap();
        }
        let ids: Vec<_> = db.recent(10).unwrap().into_iter().map(|t| t.id).collect();
        assert_eq!(ids, ["c", "a", "b"]);
        assert_eq!(db.most_played(10).unwrap(), [track("a")]);
    }

    #[test]
    fn playlist_menjaga_urutan_dan_menolak_ganda() {
        let db = Db::in_memory().unwrap();
        let id = db.create_playlist("Pagi").unwrap();
        assert!(db.add_to_playlist(id, &track("b")).unwrap());
        assert!(db.add_to_playlist(id, &track("a")).unwrap());
        assert!(!db.add_to_playlist(id, &track("b")).unwrap());
        assert_eq!(db.playlist_tracks(id).unwrap(), [track("b"), track("a")]);
        let info = &db.playlists().unwrap()[0];
        assert_eq!(
            (info.count, info.artwork.as_deref()),
            (2, Some("https://x/b"))
        );
        db.delete_playlist(id).unwrap();
        assert!(db.playlists().unwrap().is_empty());
        assert!(db.playlist_tracks(id).unwrap().is_empty());
    }

    #[test]
    fn data_bertahan_setelah_dibuka_ulang() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("pustaka.db");
        Db::open(&path)
            .unwrap()
            .set_setting("tema", &"gelap")
            .unwrap();
        let db = Db::open(&path).unwrap();
        assert_eq!(
            db.setting::<String>("tema").unwrap().as_deref(),
            Some("gelap")
        );
        assert_eq!(db.setting::<String>("lain").unwrap(), None);
    }
}
