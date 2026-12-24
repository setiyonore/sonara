use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

#[cfg(target_os = "android")]
use cpal::BufferSize;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Device, ErrorKind, FromSample, SampleFormat, SizedSample, Stream, StreamConfig};
use rtrb::{Consumer, Producer, RingBuffer};

use crate::{AudioError, Result};

/// Audio yang sudah tercampur tetapi belum terdengar. Android diberi ruang
/// lebih besar agar tahan terhadap jeda penjadwalan CPU / layar redup.
#[cfg(target_os = "android")]
const RING_MS: usize = 300;
#[cfg(not(target_os = "android"))]
const RING_MS: usize = 120;

/// Tujuan akhir audio: perangkat sungguhan, atau tujuan bisu yang berjalan
/// seiring waktu saat tidak ada perangkat suara.
pub(crate) enum Output {
    Device {
        _stream: Stream,
        broken: Arc<AtomicBool>,
    },
    Null {
        consumer: Consumer<f32>,
        since: Instant,
        eaten: u64,
        rate: u32,
    },
}

fn ring(rate: u32) -> (Producer<f32>, Consumer<f32>) {
    RingBuffer::new(rate as usize * RING_MS / 1000 * 2)
}

fn out_err(e: impl std::fmt::Display) -> AudioError {
    AudioError::Output(e.to_string())
}

impl Output {
    pub fn null(rate: u32) -> (Self, Producer<f32>) {
        let (producer, consumer) = ring(rate);
        (
            Self::Null {
                consumer,
                since: Instant::now(),
                eaten: 0,
                rate,
            },
            producer,
        )
    }

    /// Membuka perangkat bawaan. Kalau `rate` diisi, laju itu dipertahankan
    /// supaya dek yang sudah terbuka tetap cocok.
    pub fn open(rate: Option<u32>) -> Result<(Self, Producer<f32>, u32)> {
        let device = cpal::default_host()
            .default_output_device()
            .ok_or_else(|| out_err("tidak ada perangkat keluaran"))?;
        let default = device.default_output_config().map_err(out_err)?;
        let format = default.sample_format();
        let mut config: StreamConfig = default.into();
        if let Some(rate) = rate {
            config.sample_rate = rate;
        }
        let rate = config.sample_rate;
        let (producer, consumer) = ring(rate);
        let broken = Arc::new(AtomicBool::new(false));
        let flag = broken.clone();

        // Di Android (terutama Bluetooth A2DP), ukuran burst bawaan AAudio
        // terlalu kecil sehingga sering xrun/patah-patah. Buffer tetap 2048
        // bingkai (~42 ms callback, kapasitas ~85 ms) membuat Bluetooth stabil;
        // kalau ditolak perangkat, otomatis jatuh ke bawaan.
        #[cfg(target_os = "android")]
        let preferred = {
            let mut c = config;
            c.buffer_size = BufferSize::Fixed(2048);
            c
        };
        #[cfg(not(target_os = "android"))]
        let preferred = config;

        let stream = match build_for_format(&device, preferred, format, consumer, flag.clone()) {
            Ok(s) => s,
            #[cfg(target_os = "android")]
            Err(first) => {
                log::debug!("buffer tetap AAudio ditolak ({first}), mencoba bawaan");
                let (p2, c2) = ring(rate);
                let s = build_for_format(&device, config, format, c2, flag)?;
                s.play().map_err(out_err)?;
                return Ok((Self::Device { _stream: s, broken }, p2, rate));
            }
            #[cfg(not(target_os = "android"))]
            Err(e) => return Err(e),
        };
        stream.play().map_err(out_err)?;
        Ok((
            Self::Device {
                _stream: stream,
                broken,
            },
            producer,
            rate,
        ))
    }

    pub fn is_broken(&self) -> bool {
        matches!(self, Self::Device { broken, .. } if broken.load(Ordering::Relaxed))
    }

    /// Hanya untuk tujuan bisu: membuang audio secepat waktu berjalan.
    pub fn tick(&mut self) {
        if let Self::Null {
            consumer,
            since,
            eaten,
            rate,
        } = self
        {
            let due = (since.elapsed().as_secs_f64() * f64::from(*rate)) as u64;
            let n = ((due - *eaten) as usize * 2).min(consumer.slots());
            if let Ok(chunk) = consumer.read_chunk(n) {
                chunk.commit_all();
            }
            *eaten = due;
        }
    }
}

fn build_for_format(
    device: &Device,
    config: StreamConfig,
    format: SampleFormat,
    consumer: Consumer<f32>,
    broken: Arc<AtomicBool>,
) -> Result<Stream> {
    match format {
        SampleFormat::F32 => build::<f32>(device, config, consumer, broken),
        SampleFormat::I16 => build::<i16>(device, config, consumer, broken),
        SampleFormat::I32 => build::<i32>(device, config, consumer, broken),
        SampleFormat::U16 => build::<u16>(device, config, consumer, broken),
        SampleFormat::U8 => build::<u8>(device, config, consumer, broken),
        SampleFormat::F64 => build::<f64>(device, config, consumer, broken),
        other => Err(out_err(format!("format cuplikan {other} belum didukung"))),
    }
}

#[inline]
fn write_frame<T: SizedSample + FromSample<f32>>(frame: &mut [T], l: f32, r: f32) {
    if let [only] = frame {
        *only = T::from_sample((l + r) * 0.5);
        return;
    }
    for (i, s) in frame.iter_mut().enumerate() {
        *s = T::from_sample(match i {
            0 => l,
            1 => r,
            _ => 0.0,
        });
    }
}

fn build<T: SizedSample + FromSample<f32>>(
    device: &Device,
    config: StreamConfig,
    mut consumer: Consumer<f32>,
    broken: Arc<AtomicBool>,
) -> Result<Stream> {
    let channels = config.channels as usize;
    device
        .build_output_stream(
            config,
            move |data: &mut [T], _: &cpal::OutputCallbackInfo| {
                // Tarik sekaligus satu blok per callback agar hanya ada satu
                // operasi atomik (bukan puluhan ribu kali per detik di ARM64).
                let total_frames = data.len() / channels.max(1);
                let avail_samples = (consumer.slots() & !1).min(total_frames * 2);
                let mut written_frames = 0usize;

                if avail_samples > 0
                    && let Ok(chunk) = consumer.read_chunk(avail_samples)
                {
                    let (a, b) = chunk.as_slices();
                    let mut idx = 0usize;
                    let next = |i: &mut usize| -> f32 {
                        let p = *i;
                        *i += 1;
                        if p < a.len() { a[p] } else { b[p - a.len()] }
                    };
                    let frames_ready = avail_samples / 2;
                    for frame in data[..frames_ready * channels].chunks_exact_mut(channels) {
                        let l = next(&mut idx);
                        let r = next(&mut idx);
                        write_frame(frame, l, r);
                    }
                    chunk.commit_all();
                    written_frames = frames_ready;
                }

                if written_frames < total_frames {
                    for s in &mut data[written_frames * channels..] {
                        *s = T::from_sample(0.0);
                    }
                }
            },
            move |e| match e.kind() {
                ErrorKind::Xrun | ErrorKind::RealtimeDenied => log::debug!("suara: {e}"),
                _ => {
                    log::warn!("perangkat suara bermasalah: {e}");
                    broken.store(true, Ordering::Relaxed);
                }
            },
            None,
        )
        .map_err(out_err)
}
