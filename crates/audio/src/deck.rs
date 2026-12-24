use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread;
use std::time::Duration;

use rtrb::{Consumer, Producer, RingBuffer};

use crate::decoder::{Decoder, Input};
use crate::resample::StereoResampler;
use crate::{AudioError, Result};

/// Lama audio matang yang disimpan di depan posisi putar.
const BUFFER_SECS: usize = 16;

/// Satu jalur dari utas dekoder ke mixer. Setiap lompatan membuat jalur baru,
/// jadi sisa audio lama ikut terbuang bersama jalur lamanya.
struct Lane {
    producer: Producer<f32>,
    done: Arc<AtomicBool>,
}

struct Seek {
    secs: f64,
    lane: Lane,
}

/// Satu lagu yang siap diputar: utas dekoder ditambah penyangga PCM stereo
/// pada laju keluaran.
pub struct Deck {
    consumer: Consumer<f32>,
    done: Arc<AtomicBool>,
    failed: Arc<AtomicBool>,
    control: Sender<Seek>,
    rate: u32,
    duration: Option<f64>,
    /// Posisi dalam cuplikan stereo pada laju keluaran.
    position: u64,
    gain: f32,
}

fn new_lane(rate: u32) -> (Lane, Consumer<f32>, Arc<AtomicBool>) {
    let (producer, consumer) = RingBuffer::new(rate as usize * 2 * BUFFER_SECS);
    let done = Arc::new(AtomicBool::new(false));
    (
        Lane {
            producer,
            done: done.clone(),
        },
        consumer,
        done,
    )
}

impl Deck {
    /// Membuka lagu. Memblokir sampai header terbaca, jadi panggil di luar utas
    /// antarmuka.
    pub fn open(input: Input, output_rate: u32, gain_db: f32) -> Result<Self> {
        let decoder = Decoder::open(input)?;
        let duration = decoder.duration();
        let (lane, consumer, done) = new_lane(output_rate);
        let failed = Arc::new(AtomicBool::new(false));
        let (control, rx) = channel();
        let resampler = StereoResampler::new(decoder.rate(), output_rate)?;
        let worker = Worker {
            decoder,
            resampler,
            output_rate,
            failed: failed.clone(),
            rx,
        };
        thread::Builder::new()
            .name("sonara-dek".into())
            .spawn(move || worker.run(lane))
            .map_err(|e| AudioError::Decode(e.to_string()))?;
        Ok(Self {
            consumer,
            done,
            failed,
            control,
            rate: output_rate,
            duration,
            position: 0,
            gain: 10f32.powf(gain_db.clamp(-24.0, 6.0) / 20.0),
        })
    }

    pub fn duration(&self) -> Option<f64> {
        self.duration
    }

    pub fn position(&self) -> f64 {
        self.position as f64 / f64::from(self.rate)
    }

    pub(crate) fn gain(&self) -> f32 {
        self.gain
    }

    pub(crate) fn failed(&self) -> bool {
        self.failed.load(Ordering::Acquire)
    }

    /// Bingkai yang tersisa menurut durasi lagu, atau `None` kalau tidak diketahui.
    pub(crate) fn remaining(&self) -> Option<u64> {
        let total = (self.duration? * f64::from(self.rate)) as u64;
        Some(total.saturating_sub(self.position))
    }

    pub(crate) fn buffered(&self) -> usize {
        self.consumer.slots() / 2
    }

    /// Dekoder sudah selesai dan semua audionya sudah diambil.
    pub(crate) fn finished(&self) -> bool {
        // Urutannya penting: baca tanda selesai dulu, baru isi penyangga.
        self.done.load(Ordering::Acquire) && self.consumer.is_empty()
    }

    /// Dekoder tidak akan menambah audio lagi.
    pub(crate) fn drained(&self) -> bool {
        self.done.load(Ordering::Acquire)
    }

    /// Mengisi `out` sebanyak yang tersedia dan mengembalikan jumlah bingkainya.
    pub(crate) fn read(&mut self, out: &mut [f32]) -> usize {
        let want = (out.len() / 2).min(self.buffered());
        if want > 0
            && self
                .consumer
                .pop_entire_slice(&mut out[..want * 2])
                .is_err()
        {
            return 0;
        }
        self.position += want as u64;
        want
    }

    pub fn seek(&mut self, secs: f64) {
        let secs = secs.clamp(0.0, self.duration.unwrap_or(f64::MAX));
        let (lane, consumer, done) = new_lane(self.rate);
        if self.control.send(Seek { secs, lane }).is_ok() {
            self.consumer = consumer;
            self.done = done;
            self.position = (secs * f64::from(self.rate)) as u64;
        }
    }
}

struct Worker {
    decoder: Decoder,
    resampler: StereoResampler,
    output_rate: u32,
    failed: Arc<AtomicBool>,
    rx: Receiver<Seek>,
}

enum Flow {
    Seek(Seek),
    Closed,
}

impl Worker {
    fn run(mut self, mut lane: Lane) {
        loop {
            let flow = self.fill(&mut lane);
            lane.done.store(true, Ordering::Release);
            let next = match flow {
                Ok(Some(flow)) => flow,
                Ok(None) => self.rx.recv().map_or(Flow::Closed, Flow::Seek),
                Err(e) => {
                    log::warn!("dekode berhenti: {e}");
                    self.failed.store(true, Ordering::Release);
                    self.rx.recv().map_or(Flow::Closed, Flow::Seek)
                }
            };
            let Flow::Seek(mut seek) = next else { return };
            // Saat bilah digeser cepat, hanya tujuan terakhir yang dikerjakan.
            while let Ok(newer) = self.rx.try_recv() {
                seek = newer;
            }
            self.failed.store(false, Ordering::Release);
            if let Err(e) = self.seek(seek.secs) {
                log::warn!("gagal melompat: {e}");
                self.failed.store(true, Ordering::Release);
            }
            lane = seek.lane;
        }
    }

    fn seek(&mut self, secs: f64) -> Result<()> {
        self.decoder.seek(secs)?;
        self.resampler = StereoResampler::new(self.decoder.rate(), self.output_rate)?;
        Ok(())
    }

    /// Mendekode sampai lagu habis (`None`) atau ada perintah baru.
    fn fill(&mut self, lane: &mut Lane) -> Result<Option<Flow>> {
        let (mut pcm, mut out) = (Vec::new(), Vec::new());
        loop {
            pcm.clear();
            out.clear();
            let more = self.decoder.next(&mut pcm)?;
            if more {
                if self.decoder.rate() != self.resampler.input_rate() {
                    self.resampler = StereoResampler::new(self.decoder.rate(), self.output_rate)?;
                }
                self.resampler.process(&pcm, &mut out)?;
            } else {
                self.resampler.finish(&mut out)?;
            }
            let mut rest = &out[..];
            loop {
                // Dorong per bingkai utuh supaya kiri dan kanan tidak tertukar.
                let n = rest.len().min(lane.producer.slots() & !1);
                if n > 0 && lane.producer.push_entire_slice(&rest[..n]).is_ok() {
                    rest = &rest[n..];
                }
                let wait = if rest.is_empty() { 0 } else { 20 };
                match self.rx.recv_timeout(Duration::from_millis(wait)) {
                    Ok(seek) => return Ok(Some(Flow::Seek(seek))),
                    Err(RecvTimeoutError::Disconnected) => return Ok(Some(Flow::Closed)),
                    Err(RecvTimeoutError::Timeout) => {}
                }
                if rest.is_empty() {
                    break;
                }
            }
            if !more {
                return Ok(None);
            }
        }
    }
}
