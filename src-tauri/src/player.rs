//! Penghubung antrean, sumber lagu, dan mesin audio.

use std::path::Path;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use serde::Serialize;
use sonara_audio::{Deck, Engine, Event, Input};
use sonara_core::db::Db;
use sonara_core::model::{Source, Track};
use sonara_core::queue::{Entry, Queue, Repeat};
use tauri::{AppHandle, Emitter};

use crate::error::{Failure, Reply};
use crate::media::{Control, Media, NowPlaying};
use crate::settings::Settings;
use crate::sources::Sources;

/// Berhenti mencoba setelah lagu sebanyak ini gagal berturut-turut.
const MAX_FAILURES: u32 = 3;
/// Tombol sebelumnya mengulang lagu kalau sudah lewat waktu ini.
const RESTART_AFTER: f64 = 4.0;

#[derive(Default)]
struct Session {
    queue: Queue,
    /// Lagu yang benar-benar dimuat di mesin audio.
    loaded: Option<u64>,
    loading: bool,
    buffering: bool,
    paused: bool,
    /// Posisi awal untuk lagu yang belum dimuat, dari sesi sebelumnya.
    resume_at: f64,
    sleep: Option<Sleep>,
}

#[derive(Clone, Copy)]
enum Sleep {
    At(Instant),
    EndOfTrack,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerState {
    current: Option<Entry>,
    playing: bool,
    /// Sedang mengambil atau menunggu audio.
    busy: bool,
    shuffle: bool,
    repeat: Repeat,
    liked: bool,
    /// Sisa timer tidur dalam detik. Nol berarti berhenti di akhir lagu.
    sleep: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct QueueState {
    entries: Vec<Entry>,
    position: usize,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Progress {
    position: f64,
    duration: f64,
}

pub struct Player {
    app: AppHandle,
    engine: Engine,
    db: Arc<Db>,
    sources: Arc<Sources>,
    settings: Arc<Mutex<Settings>>,
    session: Mutex<Session>,
    media: Mutex<Option<Media>>,
    /// Naik setiap ada lagu baru yang diminta. Pemuatan lama yang selesai
    /// belakangan dikenali dari angka ini lalu dibuang.
    request: AtomicU64,
    failures: AtomicU32,
    radio_seed: AtomicU64,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Player {
    pub fn start(
        app: AppHandle,
        db: Arc<Db>,
        sources: Arc<Sources>,
        settings: Arc<Mutex<Settings>>,
    ) -> Reply<Arc<Self>> {
        let (tx, rx) = mpsc::channel();
        let engine = Engine::start(move |e| {
            let _ = tx.send(e);
        })?;
        let session = Session {
            queue: db.setting("queue").ok().flatten().unwrap_or_default(),
            resume_at: db.setting("position").ok().flatten().unwrap_or(0.0),
            paused: true,
            ..Default::default()
        };
        let player = Arc::new(Self {
            app,
            engine,
            db,
            sources,
            settings,
            session: Mutex::new(session),
            media: Mutex::new(None),
            request: AtomicU64::new(0),
            failures: AtomicU32::new(0),
            radio_seed: AtomicU64::new(0),
        });
        player.apply_settings();

        let weak = Arc::downgrade(&player);
        spawn("sonara-kejadian", move || {
            for event in rx {
                let Some(p) = weak.upgrade() else { return };
                p.on_event(event);
            }
        });
        let weak: Weak<Self> = Arc::downgrade(&player);
        spawn("sonara-detak", move || {
            loop {
                thread::sleep(Duration::from_secs(1));
                let Some(p) = weak.upgrade() else { return };
                p.on_tick();
            }
        });
        Ok(player)
    }

    /// Dipanggil setelah jendela ada, karena Windows butuh pegangan jendela.
    pub fn attach_media(self: &Arc<Self>) {
        let weak = Arc::downgrade(self);
        let media = Media::new(&self.app, move |control| {
            let Some(p) = weak.upgrade() else { return };
            // Panggilan balik sistem tidak boleh tertahan oleh kerja pemutar.
            spawn("sonara-kontrol", move || p.on_control(control));
        });
        *lock(&self.media) = Some(media);
        self.publish();
    }

    fn on_control(self: &Arc<Self>, control: Control) {
        match control {
            Control::Play => self.set_paused(false),
            Control::Pause | Control::Stop => self.set_paused(true),
            Control::Toggle => self.toggle(),
            Control::Next => self.skip(),
            Control::Previous => self.previous(),
            Control::Seek(to) => self.seek(to),
            Control::SeekBy(by) => self.seek(self.progress().position + by),
        }
    }

    pub fn apply_settings(&self) {
        let s = lock(&self.settings).clone();
        self.engine.set_crossfade(s.crossfade);
        self.engine.set_eq(s.eq());
        self.engine.set_volume(s.volume);
    }

    // Pemutaran

    /// Memutar lagu yang ditunjuk antrean. Pemuatannya di utas lain.
    fn load_current(self: &Arc<Self>, at: f64) {
        let ticket = self.request.fetch_add(1, Ordering::SeqCst) + 1;
        let entry = {
            let mut s = lock(&self.session);
            let Some(entry) = s.queue.current().cloned() else {
                return;
            };
            s.loading = true;
            s.paused = false;
            s.loaded = None;
            s.resume_at = at;
            entry
        };
        self.engine.stop();
        self.publish();
        let me = self.clone();
        spawn("sonara-muat", move || {
            let opened = me.open(&entry.track);
            let mut s = lock(&me.session);
            if me.request.load(Ordering::SeqCst) != ticket {
                return;
            }
            s.loading = false;
            match opened {
                Ok(deck) => {
                    s.loaded = Some(entry.uid);
                    me.engine.play(entry.uid, deck);
                    if s.resume_at > 0.0 {
                        me.engine.seek(s.resume_at);
                    }
                    me.engine.set_paused(s.paused);
                    drop(s);
                    me.publish();
                }
                Err(e) => {
                    drop(s);
                    me.on_failure(&entry.track, &e);
                }
            }
        });
    }

    fn open(&self, track: &Track) -> Reply<Deck> {
        let normalize = lock(&self.settings).normalize;
        let (input, gain) = match track.source {
            Source::Local => {
                let path = Path::new(&track.id);
                let file = std::fs::File::open(path).map_err(|e| Failure::new("storage", e))?;
                let len = file.metadata().ok().map(|m| m.len());
                let extension = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(str::to_lowercase);
                let gain = normalize
                    .then(|| sonara_core::local::replay_gain(path))
                    .flatten();
                (
                    Input {
                        reader: Box::new(file),
                        len,
                        extension,
                    },
                    gain.unwrap_or(0.0),
                )
            }
            Source::Youtube => {
                let (file, loudness) = self.sources.open_stream(&track.id)?;
                let len = Some(file.len());
                // Hanya menurunkan yang terlalu keras. Menaikkan bisa membuat pecah.
                let gain = if normalize { -loudness.max(0.0) } else { 0.0 };
                (
                    Input {
                        reader: Box::new(file),
                        len,
                        extension: Some("m4a".into()),
                    },
                    gain,
                )
            }
        };
        Ok(Deck::open(input, self.engine.output_rate(), gain)?)
    }

    fn on_failure(self: &Arc<Self>, track: &Track, e: &Failure) {
        log::warn!("gagal memutar {}: {}", track.key(), e.message);
        let _ = self.app.emit("player-error", (e, &track.title));
        let failed = self.failures.fetch_add(1, Ordering::SeqCst) + 1;
        // Tanpa jaringan, melompat hanya akan menghabiskan antrean.
        let advanced = e.kind != "network"
            && failed < MAX_FAILURES
            && lock(&self.session).queue.advance(false).is_some();
        if advanced {
            self.load_current(0.0);
        } else {
            self.failures.store(0, Ordering::SeqCst);
            lock(&self.session).paused = true;
            self.publish();
        }
    }

    fn on_event(self: &Arc<Self>, event: Event) {
        match event {
            Event::Started { id } => {
                self.failures.store(0, Ordering::SeqCst);
                let (track, ends_here) = {
                    let mut s = lock(&self.session);
                    if self.superseded(&s, id) {
                        return;
                    }
                    let ends_here = s.loaded.is_some_and(|l| l != id)
                        && matches!(s.sleep, Some(Sleep::EndOfTrack));
                    s.queue.jump(id);
                    s.loaded = Some(id);
                    s.resume_at = 0.0;
                    s.buffering = false;
                    (s.queue.current().map(|e| e.track.clone()), ends_here)
                };
                if let Some(t) = track
                    && let Err(e) = self.db.record_play(&t)
                {
                    log::warn!("riwayat gagal disimpan: {e}");
                }
                if ends_here {
                    lock(&self.session).sleep = None;
                    self.set_paused(true);
                }
                self.publish();
                self.publish_queue();
                self.maybe_top_up_radio();
            }
            Event::NeedNext { id } => {
                let me = self.clone();
                spawn("sonara-siap", move || me.prepare_next(id));
            }
            Event::Finished { id } => {
                let next = {
                    let mut s = lock(&self.session);
                    if self.superseded(&s, id) {
                        return;
                    }
                    s.loaded = None;
                    if s.sleep
                        .take_if(|x| matches!(x, Sleep::EndOfTrack))
                        .is_some()
                    {
                        s.queue.advance(true);
                        false
                    } else {
                        s.queue.advance(true).is_some()
                    }
                };
                if next {
                    self.load_current(0.0);
                } else {
                    lock(&self.session).paused = true;
                    self.publish();
                    self.publish_queue();
                }
            }
            Event::Failed { id } => {
                let track = {
                    let s = lock(&self.session);
                    if self.superseded(&s, id) {
                        return;
                    }
                    s.queue.get(id).map(|e| e.track.clone())
                };
                // Alamat audio bisa kedaluwarsa di tengah lagu, jadi coba sekali lagi.
                if self.failures.fetch_add(1, Ordering::SeqCst) == 0 {
                    self.load_current(self.engine.position());
                } else if let Some(t) = track {
                    self.on_failure(&t, &Failure::new("audio", "aliran audio terputus"));
                }
            }
            Event::Buffering(on) => {
                lock(&self.session).buffering = on;
                self.publish();
            }
        }
    }

    /// Kejadian dari lagu yang sudah ditinggalkan pengguna.
    fn superseded(&self, s: &Session, id: u64) -> bool {
        s.loading || s.queue.get(id).is_none()
    }

    fn prepare_next(self: &Arc<Self>, playing: u64) {
        let peek = || {
            let s = lock(&self.session);
            (s.loaded == Some(playing)).then(|| s.queue.peek_next(true).cloned())
        };
        let Some(mut next) = peek() else { return };
        if next.is_none() && lock(&self.settings).autoplay {
            if let Err(e) = self.extend_with_radio(playing) {
                log::warn!("radio gagal dimuat: {}", e.message);
            }
            next = peek().flatten();
        }
        let Some(next) = next else { return };
        match self.open(&next.track) {
            Ok(deck) => {
                // Antrean bisa berubah selagi lagu dibuka.
                let s = lock(&self.session);
                let still = s.queue.peek_next(true).is_some_and(|e| e.uid == next.uid);
                if s.loaded == Some(playing) && still {
                    self.engine.queue_next(next.uid, deck);
                }
            }
            // Dicoba lagi lewat jalur biasa saat lagu ini habis.
            Err(e) => log::warn!("lagu berikutnya belum siap: {}", e.message),
        }
    }

    fn extend_with_radio(&self, seed: u64) -> Reply<usize> {
        let Some(track) = lock(&self.session).queue.get(seed).map(|e| e.track.clone()) else {
            return Ok(0);
        };
        if track.source != Source::Youtube {
            return Ok(0);
        }
        let tracks = self.sources.radio(&track.id)?;
        let mut s = lock(&self.session);
        // Pastikan antrean masih memuat lagu benihnya.
        if s.queue.get(seed).is_none() {
            return Ok(0);
        }
        let known: std::collections::HashSet<String> = s
            .queue
            .entries()
            .iter()
            .map(|e| e.track.id.clone())
            .collect();
        let fresh: Vec<Track> = tracks
            .into_iter()
            .filter(|t| !known.contains(&t.id))
            .take(25)
            .collect();
        let added = fresh.len();
        if added > 0 {
            s.queue.append(fresh);
            drop(s);
            self.engine.clear_next();
            self.publish_queue();
        }
        Ok(added)
    }

    /// Jika `autoplay` aktif dan sisa antrean menipis (<= 2 lagu), otomatis
    /// tambah rekomendasi serupa di latar seperti YouTube Music / Spotify.
    fn maybe_top_up_radio(self: &Arc<Self>) {
        if !lock(&self.settings).autoplay {
            return;
        }
        let seed = {
            let s = lock(&self.session);
            let entries = s.queue.entries();
            if entries.is_empty() || s.queue.repeat == Repeat::One {
                return;
            }
            if entries.len() > 1 && s.queue.repeat == Repeat::All {
                return;
            }
            let remaining = entries.len().saturating_sub(s.queue.position() + 1);
            if remaining > 2 {
                return;
            }
            entries
                .last()
                .filter(|e| e.track.source == Source::Youtube)
                .map(|e| e.uid)
        };
        if let Some(seed) = seed
            && self.radio_seed.swap(seed, Ordering::AcqRel) != seed
        {
            let me = self.clone();
            spawn("sonara-radio-otomatis", move || {
                let result = me.extend_with_radio(seed);
                let _ =
                    me.radio_seed
                        .compare_exchange(seed, 0, Ordering::AcqRel, Ordering::Acquire);
                if let Err(e) = result {
                    log::warn!("radio otomatis gagal dimuat: {}", e.message);
                }
            });
        }
    }

    pub fn play(self: &Arc<Self>, tracks: Vec<Track>, start: usize) {
        if tracks.is_empty() {
            return;
        }
        self.failures.store(0, Ordering::SeqCst);
        lock(&self.session).queue.replace(tracks, start);
        self.load_current(0.0);
        self.publish_queue();
        self.maybe_top_up_radio();
    }

    /// Memulai radio dari sebuah lagu dan mengembalikan jumlah lagu rekomendasi
    /// yang berhasil ditambahkan. Bila lagu itu sudah sedang diputar, pemutaran
    /// tidak diulang dari awal — cukup memperbarui daftar lagu berikutnya.
    pub fn play_radio(self: &Arc<Self>, track: Track) -> Reply<usize> {
        let same = {
            let s = lock(&self.session);
            s.queue
                .current()
                .filter(|e| e.track.source == track.source && e.track.id == track.id)
                .map(|e| e.uid)
        };
        let seed = if let Some(uid) = same {
            lock(&self.session).queue.clear_upcoming();
            self.engine.clear_next();
            self.publish_queue();
            uid
        } else {
            let id = track.id.clone();
            self.failures.store(0, Ordering::SeqCst);
            lock(&self.session).queue.replace(vec![track], 0);
            self.load_current(0.0);
            self.publish_queue();
            let Some(uid) = lock(&self.session)
                .queue
                .current()
                .filter(|e| e.track.id == id)
                .map(|e| e.uid)
            else {
                return Ok(0);
            };
            uid
        };
        self.extend_with_radio(seed)
    }

    pub fn toggle(self: &Arc<Self>) {
        let paused = lock(&self.session).paused;
        self.set_paused(!paused);
    }

    pub fn set_paused(self: &Arc<Self>, paused: bool) {
        let (needs_load, at) = {
            let mut s = lock(&self.session);
            s.paused = paused;
            (!paused && s.loaded.is_none() && !s.loading, s.resume_at)
        };
        if needs_load {
            self.load_current(at);
        } else {
            self.engine.set_paused(paused);
            self.publish();
        }
        if paused {
            self.save();
        }
    }

    pub fn skip(self: &Arc<Self>) {
        let moved = lock(&self.session).queue.advance(false).is_some();
        if moved {
            self.load_current(0.0);
            self.publish_queue();
            return;
        }
        // Antrean habis: sambung dengan radio kalau diizinkan.
        let seed = lock(&self.session).queue.current().map(|e| e.uid);
        if let (Some(seed), true) = (seed, lock(&self.settings).autoplay) {
            if let Err(e) = self.extend_with_radio(seed) {
                log::warn!("radio gagal dimuat: {}", e.message);
            }
            if lock(&self.session).queue.advance(false).is_some() {
                self.load_current(0.0);
                self.publish_queue();
            }
        }
    }

    pub fn previous(self: &Arc<Self>) {
        if self.progress().position > RESTART_AFTER {
            self.seek(0.0);
            return;
        }
        if lock(&self.session).queue.back().is_some() {
            self.load_current(0.0);
            self.publish_queue();
        }
    }

    pub fn seek(&self, to: f64) {
        let to = to.max(0.0);
        let mut s = lock(&self.session);
        if s.loaded.is_some() {
            self.engine.seek(to);
        } else {
            s.resume_at = to;
        }
        drop(s);
        self.publish_media(to);
    }

    pub fn set_volume(&self, volume: f32) {
        let volume = volume.clamp(0.0, 1.0);
        self.engine.set_volume(volume);
        lock(&self.settings).volume = volume;
    }

    pub fn progress(&self) -> Progress {
        let s = lock(&self.session);
        let known = s
            .queue
            .current()
            .map_or(0.0, |e| e.track.duration_ms as f64 / 1000.0);
        if s.loaded.is_some() {
            let duration = Some(self.engine.duration())
                .filter(|d| *d > 0.0)
                .unwrap_or(known);
            Progress {
                position: self.engine.position().min(duration),
                duration,
            }
        } else {
            Progress {
                position: s.resume_at,
                duration: known,
            }
        }
    }

    // Antrean

    /// Mengubah antrean lalu membatalkan lagu yang sudah disiapkan, karena
    /// giliran berikutnya bisa jadi berbeda.
    fn edit<T>(&self, change: impl FnOnce(&mut Queue) -> T) -> T {
        let out = change(&mut lock(&self.session).queue);
        self.engine.clear_next();
        self.publish();
        self.publish_queue();
        out
    }

    pub fn enqueue(self: &Arc<Self>, tracks: Vec<Track>, next: bool) {
        if lock(&self.session).queue.current().is_none() {
            return self.play(tracks, 0);
        }
        self.edit(|q| {
            if next {
                tracks.into_iter().rev().for_each(|t| q.play_next(t));
            } else {
                q.append(tracks);
            }
        });
    }

    pub fn jump(self: &Arc<Self>, uid: u64) {
        if lock(&self.session).queue.jump(uid) {
            self.load_current(0.0);
            self.publish_queue();
        }
    }

    pub fn remove(&self, uid: u64) {
        self.edit(|q| q.remove(uid));
    }

    pub fn move_to(&self, uid: u64, to: usize) {
        self.edit(|q| q.move_to(uid, to));
    }

    pub fn clear_upcoming(&self) {
        self.edit(Queue::clear_upcoming);
    }

    pub fn set_shuffle(&self, on: bool) {
        self.edit(|q| q.set_shuffle(on));
    }

    pub fn set_repeat(&self, repeat: Repeat) {
        self.edit(|q| q.repeat = repeat);
    }

    /// `minutes` nol berarti berhenti di akhir lagu ini.
    pub fn set_sleep(&self, minutes: Option<u32>) {
        lock(&self.session).sleep = minutes.map(|m| match m {
            0 => Sleep::EndOfTrack,
            m => Sleep::At(Instant::now() + Duration::from_secs(u64::from(m) * 60)),
        });
        self.publish();
    }

    // Pemberitahuan dan penyimpanan

    pub fn state(&self) -> PlayerState {
        let s = lock(&self.session);
        let current = s.queue.current().cloned();
        PlayerState {
            playing: !s.paused && current.is_some(),
            busy: s.loading || s.buffering,
            shuffle: s.queue.is_shuffled(),
            repeat: s.queue.repeat,
            liked: current
                .as_ref()
                .is_some_and(|e| self.db.is_liked(&e.track).unwrap_or(false)),
            sleep: s.sleep.map(|x| match x {
                Sleep::EndOfTrack => 0,
                Sleep::At(t) => t.saturating_duration_since(Instant::now()).as_secs().max(1),
            }),
            current,
        }
    }

    pub fn queue_state(&self) -> QueueState {
        let s = lock(&self.session);
        QueueState {
            entries: s.queue.entries().to_vec(),
            position: s.queue.position(),
        }
    }

    pub fn publish(&self) {
        let _ = self.app.emit("player", self.state());
        self.publish_media(self.progress().position);
    }

    fn publish_media(&self, position: f64) {
        let duration = self.progress().duration;
        let (track, playing) = {
            let s = lock(&self.session);
            (s.queue.current().map(|e| e.track.clone()), !s.paused)
        };
        if let Some(media) = lock(&self.media).as_ref() {
            media.update(&NowPlaying {
                track: track.as_ref(),
                playing,
                position,
                duration,
            });
        }
    }

    fn publish_queue(&self) {
        let _ = self.app.emit("queue", self.queue_state());
        let queue = lock(&self.session).queue.clone();
        if let Err(e) = self.db.set_setting("queue", &queue) {
            log::warn!("antrean gagal disimpan: {e}");
        }
    }

    pub fn save(&self) {
        let _ = self.db.set_setting("position", &self.progress().position);
        let _ = self.db.set_setting("settings", &*lock(&self.settings));
    }

    fn on_tick(self: &Arc<Self>) {
        let (due, playing) = {
            let mut s = lock(&self.session);
            let due = s
                .sleep
                .take_if(|x| matches!(x, Sleep::At(t) if *t <= Instant::now()));
            (due.is_some(), !s.paused && s.loaded.is_some())
        };
        if due {
            self.set_paused(true);
        } else if playing && (self.progress().position as u64).is_multiple_of(5) {
            self.save();
        }
    }
}

fn spawn(name: &str, work: impl FnOnce() + Send + 'static) {
    if let Err(e) = thread::Builder::new().name(name.into()).spawn(work) {
        log::error!("utas {name} gagal dibuat: {e}");
    }
}
