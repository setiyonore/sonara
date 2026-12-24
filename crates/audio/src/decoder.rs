use std::io::{self, Read, Seek, SeekFrom};

use symphonia::core::codecs::audio::{AudioDecoder, AudioDecoderOptions};
use symphonia::core::errors::Error as SymError;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo, TrackType};
use symphonia::core::io::{MediaSource, MediaSourceStream};
use symphonia::core::meta::MetadataOptions;
use symphonia::core::units::{Time, TimeBase, Timestamp};

use crate::{AudioError, Result};

pub trait ReadSeek: Read + Seek + Send + Sync {}
impl<T: Read + Seek + Send + Sync> ReadSeek for T {}

/// Sumber byte untuk satu lagu: berkas lokal atau unduhan yang sedang berjalan.
pub struct Input {
    pub reader: Box<dyn ReadSeek>,
    pub len: Option<u64>,
    /// Ekstensi berkas tanpa titik, untuk membantu menebak format.
    pub extension: Option<String>,
}

struct SourceAdapter {
    reader: Box<dyn ReadSeek>,
    len: Option<u64>,
}

impl Read for SourceAdapter {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.reader.read(buf)
    }
}

impl Seek for SourceAdapter {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        self.reader.seek(pos)
    }
}

impl MediaSource for SourceAdapter {
    fn is_seekable(&self) -> bool {
        self.len.is_some()
    }
    fn byte_len(&self) -> Option<u64> {
        self.len
    }
}

/// Mendekode satu berkas menjadi PCM stereo f32 pada laju aslinya.
pub(crate) struct Decoder {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn AudioDecoder>,
    track_id: u32,
    time_base: Option<TimeBase>,
    rate: u32,
    duration: Option<f64>,
    /// Setelah lompat, cuplikan sebelum waktu ini dibuang.
    skip_until: Option<Timestamp>,
    scratch: Vec<f32>,
}

impl Decoder {
    pub fn open(input: Input) -> Result<Self> {
        let mut hint = Hint::new();
        if let Some(ext) = &input.extension {
            hint.with_extension(ext);
        }
        let source = SourceAdapter {
            reader: input.reader,
            len: input.len,
        };
        let stream = MediaSourceStream::new(Box::new(source), Default::default());
        let format = symphonia::default::get_probe()
            .probe(
                &hint,
                stream,
                FormatOptions::default(),
                MetadataOptions::default(),
            )
            .map_err(|e| AudioError::Unsupported(e.to_string()))?;

        let track = format
            .default_track(TrackType::Audio)
            .ok_or_else(|| AudioError::Unsupported("tidak ada trek audio".into()))?;
        let params = track
            .codec_params
            .as_ref()
            .and_then(|p| p.audio())
            .ok_or_else(|| AudioError::Unsupported("parameter codec kosong".into()))?;
        let decoder = symphonia::default::get_codecs()
            .make_audio_decoder(params, &AudioDecoderOptions::default())
            .map_err(|e| AudioError::Unsupported(e.to_string()))?;

        let track_id = track.id;
        let time_base = track.time_base;
        let rate = params.sample_rate.unwrap_or(44_100);
        let from_track = track
            .duration
            .zip(time_base)
            .and_then(|(d, tb)| tb.calc_duration(d))
            .map(|t| t.as_secs_f64());
        let info = format.media_info();
        let duration = from_track.or_else(|| {
            let (d, tb) = info.duration.zip(info.time_base)?;
            Some(tb.calc_duration(d)?.as_secs_f64())
        });

        Ok(Self {
            track_id,
            time_base,
            rate,
            duration: duration.filter(|d| *d > 0.0),
            format,
            decoder,
            skip_until: None,
            scratch: Vec::new(),
        })
    }

    pub fn rate(&self) -> u32 {
        self.rate
    }

    pub fn duration(&self) -> Option<f64> {
        self.duration
    }

    /// Menambahkan satu paket PCM stereo ke `out`. `false` berarti lagu habis.
    pub fn next(&mut self, out: &mut Vec<f32>) -> Result<bool> {
        loop {
            let packet = match self.format.next_packet() {
                Ok(Some(p)) => p,
                Ok(None) => return Ok(false),
                Err(SymError::ResetRequired) => {
                    self.decoder.reset();
                    continue;
                }
                Err(SymError::IoError(e)) if e.kind() == io::ErrorKind::UnexpectedEof => {
                    return Ok(false);
                }
                Err(e) => return Err(AudioError::Decode(e.to_string())),
            };
            if packet.track_id != self.track_id {
                continue;
            }
            let pts = packet.pts;
            let buf = match self.decoder.decode(&packet) {
                Ok(b) => b,
                // Satu paket rusak tidak perlu menghentikan lagu.
                Err(SymError::DecodeError(e)) => {
                    log::debug!("paket audio dilewati: {e}");
                    continue;
                }
                Err(e) => return Err(AudioError::Decode(e.to_string())),
            };

            // Laju di header bisa salah (HE-AAC), jadi pakai laju hasil dekode.
            self.rate = buf.spec().rate();
            let channels = buf.spec().channels().count();
            self.scratch.resize(buf.samples_interleaved(), 0.0);
            buf.copy_to_slice_interleaved(&mut self.scratch);

            let mut skip = 0usize;
            if let (Some(target), Some(tb)) = (self.skip_until, self.time_base) {
                let gap = tb.calc_time_saturating(target).as_secs_f64()
                    - tb.calc_time_saturating(pts).as_secs_f64();
                let frames = self.scratch.len() / channels.max(1);
                skip = ((gap * f64::from(self.rate)).round().max(0.0) as usize).min(frames);
                if skip < frames {
                    self.skip_until = None;
                }
            }
            downmix(&self.scratch[skip * channels..], channels, out);
            return Ok(true);
        }
    }

    pub fn seek(&mut self, secs: f64) -> Result<()> {
        let time = Time::try_from_secs_f64(secs.max(0.0))
            .ok_or_else(|| AudioError::Decode("posisi tidak sah".into()))?;
        let to = SeekTo::Time {
            time,
            track_id: Some(self.track_id),
        };
        let seeked = self
            .format
            .seek(SeekMode::Accurate, to)
            .map_err(|e| AudioError::Decode(e.to_string()))?;
        self.decoder.reset();
        self.skip_until = Some(seeked.required_ts);
        Ok(())
    }
}

/// Menyatukan jumlah kanal apa pun ke stereo. Urutan kanal mengikuti WAV
/// (L, R, C, LFE, surround...), dan LFE dibuang.
fn downmix(input: &[f32], channels: usize, out: &mut Vec<f32>) {
    const SIDE: f32 = std::f32::consts::FRAC_1_SQRT_2;
    match channels {
        0 => {}
        1 => out.extend(input.iter().flat_map(|s| [*s, *s])),
        2 => out.extend_from_slice(input),
        n => {
            for f in input.chunks_exact(n) {
                let center = f[2] * SIDE;
                let (mut l, mut r) = (f[0] + center, f[1] + center);
                let mut norm = 1.0 + SIDE;
                if n >= 6 {
                    l += f[4] * SIDE;
                    r += f[5] * SIDE;
                    norm += SIDE;
                }
                out.extend([l / norm, r / norm]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::downmix;

    #[test]
    fn downmix_menghasilkan_stereo() {
        let mut out = Vec::new();
        downmix(&[0.5, -0.5], 1, &mut out);
        assert_eq!(out, [0.5, 0.5, -0.5, -0.5]);

        out.clear();
        downmix(&[1.0; 6], 6, &mut out);
        assert_eq!(out.len(), 2);
        assert!(
            out.iter().all(|s| (*s - 1.0).abs() < 1e-6),
            "tidak boleh melebihi skala penuh"
        );
    }
}
