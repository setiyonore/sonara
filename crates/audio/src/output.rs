use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Device, ErrorKind, FromSample, SampleFormat, SizedSample, Stream, StreamConfig};
use rtrb::{Consumer, Producer, RingBuffer};

use crate::{AudioError, Result};

/// Audio yang sudah tercampur tetapi belum terdengar. Android diberi ruang
/// lebih besar agar tahan terhadap jeda penjadwalan CPU / layar redup.
#[cfg(target_os = "android")]
const RING_MS: usize = 220;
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
        let stream = match format {
            SampleFormat::F32 => build::<f32>(&device, config, consumer, flag),
            SampleFormat::I16 => build::<i16>(&device, config, consumer, flag),
            SampleFormat::I32 => build::<i32>(&device, config, consumer, flag),
            SampleFormat::U16 => build::<u16>(&device, config, consumer, flag),
            SampleFormat::U8 => build::<u8>(&device, config, consumer, flag),
            SampleFormat::F64 => build::<f64>(&device, config, consumer, flag),
            other => Err(out_err(format!("format cuplikan {other} belum didukung"))),
        }?;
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
                for frame in data.chunks_mut(channels) {
                    let (l, r) = match consumer.read_chunk(2) {
                        Ok(chunk) => {
                            let (a, b) = chunk.as_slices();
                            let pair = (a[0], *a.get(1).unwrap_or_else(|| &b[0]));
                            chunk.commit_all();
                            pair
                        }
                        Err(_) => (0.0, 0.0),
                    };
                    if let [only] = frame {
                        *only = T::from_sample((l + r) * 0.5);
                        continue;
                    }
                    for (i, s) in frame.iter_mut().enumerate() {
                        *s = T::from_sample(match i {
                            0 => l,
                            1 => r,
                            _ => 0.0,
                        });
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
