use serde::{Deserialize, Serialize};

use crate::model::Track;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Repeat {
    #[default]
    Off,
    All,
    One,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    /// Membedakan lagu sama yang muncul dua kali di antrean.
    pub uid: u64,
    pub track: Track,
}

/// Antrean putar. `entries` selalu dalam urutan putar; `natural` mengingat
/// urutan sebelum diacak supaya acak bisa dibatalkan.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Queue {
    entries: Vec<Entry>,
    natural: Vec<u64>,
    position: usize,
    next_uid: u64,
    shuffle: bool,
    pub repeat: Repeat,
}

impl Queue {
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub fn position(&self) -> usize {
        self.position
    }

    pub fn is_shuffled(&self) -> bool {
        self.shuffle
    }

    pub fn current(&self) -> Option<&Entry> {
        self.entries.get(self.position)
    }

    pub fn get(&self, uid: u64) -> Option<&Entry> {
        self.entries.iter().find(|e| e.uid == uid)
    }

    fn entry(&mut self, track: Track) -> Entry {
        self.next_uid += 1;
        Entry {
            uid: self.next_uid,
            track,
        }
    }

    /// Mengganti seluruh antrean dan mulai dari `start`.
    pub fn replace(&mut self, tracks: Vec<Track>, start: usize) {
        self.entries = tracks.into_iter().map(|t| self.entry(t)).collect();
        self.natural = self.entries.iter().map(|e| e.uid).collect();
        self.position = start.min(self.entries.len().saturating_sub(1));
        if self.shuffle {
            self.scramble();
        }
    }

    pub fn append(&mut self, tracks: impl IntoIterator<Item = Track>) {
        for track in tracks {
            let entry = self.entry(track);
            self.natural.push(entry.uid);
            self.entries.push(entry);
        }
    }

    pub fn play_next(&mut self, track: Track) {
        let entry = self.entry(track);
        let after = self.current().map(|e| e.uid);
        let natural_at = self
            .natural
            .iter()
            .position(|u| Some(*u) == after)
            .map_or(0, |i| i + 1);
        self.natural.insert(natural_at, entry.uid);
        let at = (self.position + 1).min(self.entries.len());
        self.entries.insert(at, entry);
    }

    /// Menghapus satu lagu. Lagu yang sedang diputar tidak bisa dihapus.
    pub fn remove(&mut self, uid: u64) -> bool {
        let Some(at) = self.entries.iter().position(|e| e.uid == uid) else {
            return false;
        };
        if at == self.position {
            return false;
        }
        self.entries.remove(at);
        self.natural.retain(|u| *u != uid);
        if at < self.position {
            self.position -= 1;
        }
        true
    }

    /// Memindahkan lagu ke indeks `to` di urutan putar.
    pub fn move_to(&mut self, uid: u64, to: usize) -> bool {
        let Some(from) = self.entries.iter().position(|e| e.uid == uid) else {
            return false;
        };
        let playing = self.current().map(|e| e.uid);
        let entry = self.entries.remove(from);
        self.entries.insert(to.min(self.entries.len()), entry);
        if !self.shuffle {
            self.natural = self.entries.iter().map(|e| e.uid).collect();
        }
        self.position = self
            .entries
            .iter()
            .position(|e| Some(e.uid) == playing)
            .unwrap_or(0);
        true
    }

    /// Mengosongkan lagu setelah yang sedang diputar.
    pub fn clear_upcoming(&mut self) {
        self.entries.truncate(self.position + 1);
        let kept: Vec<u64> = self.entries.iter().map(|e| e.uid).collect();
        self.natural.retain(|u| kept.contains(u));
    }

    pub fn jump(&mut self, uid: u64) -> bool {
        match self.entries.iter().position(|e| e.uid == uid) {
            Some(at) => {
                self.position = at;
                true
            }
            None => false,
        }
    }

    pub fn set_shuffle(&mut self, on: bool) {
        if on == self.shuffle {
            return;
        }
        self.shuffle = on;
        if on {
            self.scramble();
        } else {
            let playing = self.current().map(|e| e.uid);
            let natural = &self.natural;
            self.entries
                .sort_by_key(|e| natural.iter().position(|u| *u == e.uid));
            self.position = self
                .entries
                .iter()
                .position(|e| Some(e.uid) == playing)
                .unwrap_or(0);
        }
    }

    /// Lagu yang sedang diputar pindah ke depan, sisanya diacak.
    fn scramble(&mut self) {
        if self.entries.is_empty() {
            return;
        }
        self.entries.swap(0, self.position);
        self.position = 0;
        fastrand::shuffle(&mut self.entries[1..]);
    }

    fn next_index(&self, automatic: bool) -> Option<usize> {
        if self.entries.is_empty() {
            return None;
        }
        if automatic && self.repeat == Repeat::One {
            return Some(self.position);
        }
        if self.position + 1 < self.entries.len() {
            return Some(self.position + 1);
        }
        (self.repeat == Repeat::All).then_some(0)
    }

    /// Lagu yang akan diputar sesudah ini. `automatic` berarti lagu habis
    /// sendiri, bukan karena tombol lewati.
    pub fn peek_next(&self, automatic: bool) -> Option<&Entry> {
        self.entries.get(self.next_index(automatic)?)
    }

    pub fn advance(&mut self, automatic: bool) -> Option<&Entry> {
        self.position = self.next_index(automatic)?;
        self.current()
    }

    pub fn back(&mut self) -> Option<&Entry> {
        self.position = match (self.position, self.repeat) {
            (0, Repeat::All) => self.entries.len().checked_sub(1)?,
            (p, _) => p.saturating_sub(1),
        };
        self.current()
    }

    /// Jumlah lagu yang masih menunggu.
    pub fn upcoming(&self) -> usize {
        self.entries.len().saturating_sub(self.position + 1)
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
            title: id.into(),
            artists: vec![],
            album: None,
            duration_ms: 0,
            artwork: None,
            explicit: false,
        }
    }

    fn queue(ids: &str, start: usize) -> Queue {
        let mut q = Queue::default();
        q.replace(ids.chars().map(|c| track(&c.to_string())).collect(), start);
        q
    }

    fn ids(q: &Queue) -> String {
        q.entries().iter().map(|e| e.track.id.as_str()).collect()
    }

    #[test]
    fn maju_mengikuti_mode_ulang() {
        let mut q = queue("abc", 2);
        assert!(q.peek_next(true).is_none());
        q.repeat = Repeat::All;
        assert_eq!(q.peek_next(true).unwrap().track.id, "a");
        q.repeat = Repeat::One;
        assert_eq!(q.peek_next(true).unwrap().track.id, "c");
        assert!(
            q.peek_next(false).is_none(),
            "tombol lewati mengabaikan ulang satu"
        );
    }

    #[test]
    fn acak_bisa_dibatalkan_termasuk_lagu_sisipan() {
        let mut q = queue("abcdefgh", 3);
        q.set_shuffle(true);
        assert_eq!(q.current().unwrap().track.id, "d");
        assert_eq!(q.position(), 0);
        q.play_next(track("X"));
        assert_eq!(q.peek_next(false).unwrap().track.id, "X");
        q.set_shuffle(false);
        assert_eq!(ids(&q), "abcdXefgh");
        assert_eq!(q.current().unwrap().track.id, "d");
    }

    #[test]
    fn hapus_dan_pindah_tidak_menggeser_lagu_berjalan() {
        let mut q = queue("abcd", 2);
        let uid = |q: &Queue, id: &str| q.entries().iter().find(|e| e.track.id == id).unwrap().uid;
        let c = uid(&q, "c");
        assert!(!q.remove(c), "lagu yang diputar tidak bisa dihapus");
        let a = uid(&q, "a");
        assert!(q.remove(a));
        assert_eq!(q.current().unwrap().uid, c);
        let d = uid(&q, "d");
        assert!(q.move_to(d, 0));
        assert_eq!(ids(&q), "dbc");
        assert_eq!(q.current().unwrap().uid, c);
    }

    #[test]
    fn lagu_sama_dua_kali_tetap_terpisah() {
        let mut q = queue("aba", 0);
        let last = q.entries()[2].uid;
        assert!(q.jump(last));
        assert_eq!(q.position(), 2);
    }

    #[test]
    fn putar_berikutnya_menyisip_tepat_setelah_lagu_berjalan() {
        let mut q = queue("abcd", 1);
        assert_eq!(q.current().unwrap().track.id, "b");
        q.play_next(track("X"));
        assert_eq!(ids(&q), "abXcd");
        assert_eq!(q.position(), 1);
        assert_eq!(q.peek_next(false).unwrap().track.id, "X");
        q.play_next(track("Y"));
        assert_eq!(ids(&q), "abYXcd");
        assert_eq!(q.peek_next(true).unwrap().track.id, "Y");
    }

    #[test]
    fn mundur_dan_kosongkan() {
        let mut q = queue("abc", 1);
        assert_eq!(q.back().unwrap().track.id, "a");
        assert_eq!(q.back().unwrap().track.id, "a");
        q.clear_upcoming();
        assert_eq!(ids(&q), "a");
        assert_eq!(q.upcoming(), 0);
    }
}
