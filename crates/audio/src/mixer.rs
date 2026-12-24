//! Penggabung dua dek. Tidak menyentuh perangkat suara, jadi bisa diuji
//! langsung dengan memeriksa cuplikan keluarannya.

use std::f32::consts::FRAC_PI_2;

use crate::deck::Deck;
use crate::engine::Event;
use crate::eq::{EqSettings, Equalizer};

/// Lagu berikutnya diminta sekian detik sebelum lagu ini berakhir.
const PREPARE_SECS: f64 = 25.0;
/// Setelah kehabisan audio, tunggu cukup banyak sebelum lanjut agar tidak
/// macet-macet singkat (start-stop berulang) di jaringan seluler.
#[cfg(target_os = "android")]
const REBUFFER_SECS: f64 = 2.0;
#[cfg(not(target_os = "android"))]
const REBUFFER_SECS: f64 = 1.2;
const RAMP_SECS: f32 = 0.015;

struct Slot {
    id: u64,
    deck: Deck,
    asked_next: bool,
}

struct Fade {
    done: u64,
    len: u64,
}

pub struct Mixer {
    rate: u32,
    current: Option<Slot>,
    next: Option<(u64, Deck)>,
    fade: Option<Fade>,
    crossfade: u64,
    eq: Equalizer,
    volume: f32,
    /// Penguatan akhir yang bergerak halus menuju volume atau nol saat jeda.
    level: f32,
    paused: bool,
    buffering: bool,
    events: Vec<Event>,
    scratch: Vec<f32>,
}

impl Mixer {
    pub fn new(rate: u32) -> Self {
        Self {
            rate,
            current: None,
            next: None,
            fade: None,
            crossfade: 0,
            eq: Equalizer::new(rate),
            volume: 1.0,
            level: 0.0,
            paused: false,
            buffering: false,
            events: Vec::new(),
            scratch: Vec::new(),
        }
    }

    pub fn play(&mut self, id: u64, deck: Deck) {
        self.current = Some(Slot {
            id,
            deck,
            asked_next: false,
        });
        self.next = None;
        self.fade = None;
        self.level = 0.0;
        self.buffering = false;
        self.paused = false;
        self.events.push(Event::Started { id });
    }

    /// Menyiapkan lagu berikutnya untuk disambung tanpa jeda.
    pub fn queue_next(&mut self, id: u64, deck: Deck) {
        if self.current.is_some() && self.fade.is_none() {
            self.next = Some((id, deck));
        }
    }

    /// Membuang lagu yang sudah disiapkan, misalnya karena antrean berubah.
    pub fn clear_next(&mut self) {
        if self.fade.is_none() {
            self.next = None;
            if let Some(slot) = &mut self.current {
                slot.asked_next = false;
            }
        }
    }

    pub fn stop(&mut self) {
        self.current = None;
        self.next = None;
        self.fade = None;
        self.buffering = false;
    }

    pub fn set_paused(&mut self, paused: bool) {
        self.paused = paused;
    }

    pub fn set_volume(&mut self, volume: f32) {
        self.volume = volume.clamp(0.0, 1.0);
    }

    pub fn set_crossfade(&mut self, secs: f32) {
        self.crossfade = (secs.clamp(0.0, 12.0) * self.rate as f32) as u64;
    }

    pub fn set_eq(&mut self, settings: EqSettings) {
        self.eq.set(settings);
    }

    pub fn seek(&mut self, secs: f64) {
        // Melompat di tengah crossfade berarti tetap di lagu yang sedang masuk.
        if self.fade.take().is_some() {
            self.promote();
        }
        if let Some(slot) = &mut self.current {
            slot.deck.seek(secs);
            self.level = 0.0;
        }
    }

    pub fn position(&self) -> f64 {
        self.audible().map_or(0.0, Deck::position)
    }

    pub fn duration(&self) -> f64 {
        self.audible().and_then(Deck::duration).unwrap_or(0.0)
    }

    pub fn is_playing(&self) -> bool {
        self.current.is_some() && !self.paused
    }

    /// Benar kalau tidak ada lagi yang perlu dirender.
    pub fn is_silent(&self) -> bool {
        self.current.is_none() || (self.paused && self.level == 0.0)
    }

    pub fn take_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    /// Saat crossfade, `Started` sudah dikirim untuk lagu yang masuk, jadi
    /// posisinya juga milik lagu itu.
    fn audible(&self) -> Option<&Deck> {
        match (&self.fade, &self.next) {
            (Some(_), Some((_, deck))) => Some(deck),
            _ => self.current.as_ref().map(|s| &s.deck),
        }
    }

    fn promote(&mut self) {
        if let Some((id, deck)) = self.next.take() {
            self.current = Some(Slot {
                id,
                deck,
                asked_next: false,
            });
        }
    }

    /// Mengisi `out` (stereo selang-seling) dengan audio berikutnya.
    pub fn render(&mut self, out: &mut [f32]) {
        out.fill(0.0);
        if self.is_silent() {
            return;
        }
        let total = out.len() / 2;
        let mut at = 0;
        while at < total {
            let n = self.step(&mut out[at * 2..]);
            if n == 0 {
                break;
            }
            at += n;
        }
        self.eq.process(out);
        self.apply_level(out);
    }

    /// Merender satu potongan dan mengembalikan jumlah bingkainya. Nol berarti
    /// sisanya dibiarkan hening.
    fn step(&mut self, out: &mut [f32]) -> usize {
        if self.fade.is_some() {
            return self.step_fade(out);
        }
        let rebuffer = (REBUFFER_SECS * f64::from(self.rate)) as usize;
        let Some(slot) = &mut self.current else {
            return 0;
        };

        if slot.deck.failed() && slot.deck.finished() {
            let id = slot.id;
            self.events.push(Event::Failed { id });
            self.stop();
            return 0;
        }
        if self.buffering {
            if slot.deck.buffered() < rebuffer && !slot.deck.drained() {
                return 0;
            }
            self.buffering = false;
            self.events.push(Event::Buffering(false));
        }

        let remaining = slot.deck.remaining();
        let prepare = (PREPARE_SECS * f64::from(self.rate)) as u64 + self.crossfade;
        if !slot.asked_next && remaining.is_none_or(|r| r <= prepare) {
            slot.asked_next = true;
            self.events.push(Event::NeedNext { id: slot.id });
        }

        let mut limit = out.len() / 2;
        if self.crossfade > 0
            && let (Some(left), Some((next_id, next))) = (remaining, &self.next)
        {
            if left <= self.crossfade && left > 0 {
                // Mulai hanya kalau lagu berikutnya sudah punya cukup audio.
                if next.buffered() >= rebuffer || next.drained() {
                    self.events.push(Event::Started { id: *next_id });
                    self.fade = Some(Fade { done: 0, len: left });
                    return self.step_fade(out);
                }
            } else {
                limit = limit.min((left - self.crossfade).max(1) as usize);
            }
        }

        let got = slot.deck.read(&mut out[..limit * 2]);
        let gain = slot.deck.gain();
        out[..got * 2].iter_mut().for_each(|s| *s *= gain);
        if got > 0 {
            return got;
        }
        if slot.deck.finished() {
            if slot.deck.failed() {
                return 0;
            }
            if let Some((id, _)) = &self.next {
                // Gapless: lagu berikutnya mengisi sisa blok yang sama.
                self.events.push(Event::Started { id: *id });
                self.promote();
                return self.step(out);
            }
            let id = slot.id;
            self.stop();
            self.events.push(Event::Finished { id });
            return 0;
        }
        self.buffering = true;
        self.events.push(Event::Buffering(true));
        0
    }

    fn step_fade(&mut self, out: &mut [f32]) -> usize {
        let (Some(fade), Some(slot), Some((_, next))) =
            (&mut self.fade, &mut self.current, &mut self.next)
        else {
            self.fade = None;
            return 0;
        };
        let n = (out.len() / 2).min((fade.len - fade.done) as usize);
        self.scratch.clear();
        self.scratch.resize(n * 2, 0.0);
        slot.deck.read(&mut self.scratch);
        next.read(&mut out[..n * 2]);
        let (gain_out, gain_in) = (slot.deck.gain(), next.gain());
        for i in 0..n {
            // Kurva daya tetap: jumlah kuadrat kedua sisi selalu satu.
            let t = (fade.done + i as u64) as f32 / fade.len as f32;
            let (rise, fall) = (t * FRAC_PI_2).sin_cos();
            for c in [i * 2, i * 2 + 1] {
                out[c] = out[c] * gain_in * rise + self.scratch[c] * gain_out * fall;
            }
        }
        fade.done += n as u64;
        if fade.done >= fade.len {
            self.fade = None;
            self.promote();
        }
        n
    }

    fn apply_level(&mut self, out: &mut [f32]) {
        let target = if self.paused {
            0.0
        } else {
            self.volume * self.volume
        };
        let step = 1.0 / (RAMP_SECS * self.rate as f32);
        for frame in out.as_chunks_mut::<2>().0 {
            self.level += (target - self.level).clamp(-step, step);
            frame[0] = soft_clip(frame[0] * self.level);
            frame[1] = soft_clip(frame[1] * self.level);
        }
    }
}

/// Lurus sampai 0,9 lalu melengkung, jadi puncak tidak terpotong kasar.
fn soft_clip(x: f32) -> f32 {
    const KNEE: f32 = 0.9;
    let a = x.abs();
    if a <= KNEE {
        return x;
    }
    let over = (a - KNEE) / (1.0 - KNEE);
    x.signum() * (KNEE + (1.0 - KNEE) * over.tanh())
}
