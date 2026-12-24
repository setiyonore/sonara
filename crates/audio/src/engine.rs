use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread;
use std::time::{Duration, Instant};

use rtrb::Producer;

use crate::deck::Deck;
use crate::eq::EqSettings;
use crate::mixer::Mixer;
use crate::output::Output;
use crate::{AudioError, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// Lagu ini mulai terdengar, baik karena dipilih maupun karena giliran.
    Started {
        id: u64,
    },
    /// Lagu hampir habis. Siapkan lagu berikutnya lewat [`Engine::queue_next`].
    NeedNext {
        id: u64,
    },
    /// Lagu habis dan tidak ada yang disiapkan sesudahnya.
    Finished {
        id: u64,
    },
    Failed {
        id: u64,
    },
    Buffering(bool),
}

enum Command {
    Play(u64, Box<Deck>),
    Next(u64, Box<Deck>),
    ClearNext,
    Pause(bool),
    Seek(f64),
    Volume(f32),
    Crossfade(f32),
    Eq(EqSettings),
    Stop,
}

#[derive(Default)]
struct Status {
    position_ms: AtomicU64,
    duration_ms: AtomicU64,
    playing: AtomicBool,
    rate: AtomicU32,
}

/// Pegangan ke utas audio. Murah untuk disalin dan aman dipakai dari utas mana pun.
#[derive(Clone)]
pub struct Engine {
    tx: Sender<Command>,
    status: Arc<Status>,
}

impl Engine {
    /// Menyalakan utas audio. `on_event` dipanggil dari utas itu, jadi jangan
    /// memblokir di dalamnya.
    pub fn start(on_event: impl Fn(Event) + Send + 'static) -> Result<Self> {
        Self::spawn(on_event, false)
    }

    /// Mesin tanpa perangkat suara, untuk pengujian.
    pub fn start_silent(on_event: impl Fn(Event) + Send + 'static) -> Result<Self> {
        Self::spawn(on_event, true)
    }

    fn spawn(on_event: impl Fn(Event) + Send + 'static, silent: bool) -> Result<Self> {
        let (tx, rx) = channel();
        let status = Arc::new(Status::default());
        let (ready_tx, ready_rx) = channel();
        let shared = status.clone();
        thread::Builder::new()
            .name("sonara-audio".into())
            .spawn(move || run(&rx, &shared, &on_event, silent, &ready_tx))
            .map_err(|e| AudioError::Output(e.to_string()))?;
        ready_rx
            .recv()
            .map_err(|e| AudioError::Output(e.to_string()))?;
        Ok(Self { tx, status })
    }

    fn send(&self, cmd: Command) {
        if self.tx.send(cmd).is_err() {
            log::error!("utas audio sudah berhenti");
        }
    }

    /// Laju cuplikan yang harus dipakai saat membuka [`Deck`].
    pub fn output_rate(&self) -> u32 {
        self.status.rate.load(Ordering::Relaxed)
    }

    pub fn play(&self, id: u64, deck: Deck) {
        self.send(Command::Play(id, Box::new(deck)));
    }

    pub fn queue_next(&self, id: u64, deck: Deck) {
        self.send(Command::Next(id, Box::new(deck)));
    }

    pub fn clear_next(&self) {
        self.send(Command::ClearNext);
    }

    pub fn set_paused(&self, paused: bool) {
        self.send(Command::Pause(paused));
    }

    pub fn seek(&self, secs: f64) {
        self.send(Command::Seek(secs));
    }

    pub fn set_volume(&self, volume: f32) {
        self.send(Command::Volume(volume));
    }

    pub fn set_crossfade(&self, secs: f32) {
        self.send(Command::Crossfade(secs));
    }

    pub fn set_eq(&self, settings: EqSettings) {
        self.send(Command::Eq(settings));
    }

    pub fn stop(&self) {
        self.send(Command::Stop);
    }

    pub fn position(&self) -> f64 {
        self.status.position_ms.load(Ordering::Relaxed) as f64 / 1000.0
    }

    pub fn duration(&self) -> f64 {
        self.status.duration_ms.load(Ordering::Relaxed) as f64 / 1000.0
    }

    pub fn is_playing(&self) -> bool {
        self.status.playing.load(Ordering::Relaxed)
    }
}

#[cfg(target_os = "android")]
const BLOCK_FRAMES: usize = 1024;
#[cfg(not(target_os = "android"))]
const BLOCK_FRAMES: usize = 512;
const FALLBACK_RATE: u32 = 48_000;

fn open_output(silent: bool, rate: Option<u32>) -> (Output, Producer<f32>, u32) {
    if !silent {
        match Output::open(rate) {
            Ok(opened) => return opened,
            Err(e) => log::warn!("{e}; berjalan tanpa suara"),
        }
    }
    let rate = rate.unwrap_or(FALLBACK_RATE);
    let (output, producer) = Output::null(rate);
    (output, producer, rate)
}

fn run(
    rx: &Receiver<Command>,
    status: &Status,
    on_event: &dyn Fn(Event),
    silent: bool,
    ready: &Sender<()>,
) {
    let (mut output, mut producer, rate) = open_output(silent, None);
    status.rate.store(rate, Ordering::Relaxed);
    let _ = ready.send(());
    let mut mixer = Mixer::new(rate);
    let mut block = vec![0f32; BLOCK_FRAMES * 2];
    let mut retry_at = Instant::now();

    loop {
        // Saat hening tidak ada yang dikejar, jadi tidur lebih lama.
        let wait = if mixer.is_silent() { 100 } else { 6 };
        match rx.recv_timeout(Duration::from_millis(wait)) {
            Ok(cmd) => {
                apply(&mut mixer, cmd);
                while let Ok(cmd) = rx.try_recv() {
                    apply(&mut mixer, cmd);
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }

        let lost = output.is_broken() || (!silent && matches!(output, Output::Null { .. }));
        if lost && !mixer.is_silent() && Instant::now() >= retry_at {
            retry_at = Instant::now() + Duration::from_secs(3);
            (output, producer, _) = open_output(false, Some(rate));
        }

        output.tick();
        while !mixer.is_silent() && producer.slots() >= block.len() {
            mixer.render(&mut block);
            if producer.push_entire_slice(&block).is_err() {
                break;
            }
        }

        status
            .position_ms
            .store((mixer.position() * 1000.0) as u64, Ordering::Relaxed);
        status
            .duration_ms
            .store((mixer.duration() * 1000.0) as u64, Ordering::Relaxed);
        status.playing.store(mixer.is_playing(), Ordering::Relaxed);
        for event in mixer.take_events() {
            on_event(event);
        }
    }
}

fn apply(mixer: &mut Mixer, cmd: Command) {
    match cmd {
        Command::Play(id, deck) => mixer.play(id, *deck),
        Command::Next(id, deck) => mixer.queue_next(id, *deck),
        Command::ClearNext => mixer.clear_next(),
        Command::Pause(p) => mixer.set_paused(p),
        Command::Seek(s) => mixer.seek(s),
        Command::Volume(v) => mixer.set_volume(v),
        Command::Crossfade(s) => mixer.set_crossfade(s),
        Command::Eq(s) => mixer.set_eq(s),
        Command::Stop => mixer.stop(),
    }
}
