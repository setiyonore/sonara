use rubato::audioadapter_buffers::direct::InterleavedSlice;
use rubato::{Fft, FixedSync, Resampler};

use crate::{AudioError, Result};

const CHUNK: usize = 1024;

/// Mengubah laju cuplikan PCM stereo. Panjang keluarannya tepat
/// `masukan * rasio`, supaya sambungan antar lagu tidak berjeda.
pub(crate) struct StereoResampler {
    inner: Option<Fft<f32>>,
    from: u32,
    to: u32,
    pending: Vec<f32>,
    buf: Vec<f32>,
    /// Tundaan filter yang harus dibuang dari awal keluaran.
    delay: usize,
    in_frames: u64,
    out_frames: u64,
}

impl StereoResampler {
    pub fn new(from: u32, to: u32) -> Result<Self> {
        let inner = if from == to {
            None
        } else {
            Some(
                Fft::<f32>::new(from as usize, to as usize, CHUNK, 2, FixedSync::Input)
                    .map_err(|e| AudioError::Unsupported(e.to_string()))?,
            )
        };
        let delay = inner.as_ref().map_or(0, |r| r.output_delay());
        let buf = vec![0.0; inner.as_ref().map_or(0, |r| r.output_frames_max() * 2)];
        Ok(Self {
            inner,
            from,
            to,
            pending: Vec::new(),
            buf,
            delay,
            in_frames: 0,
            out_frames: 0,
        })
    }

    pub fn input_rate(&self) -> u32 {
        self.from
    }

    pub fn process(&mut self, input: &[f32], out: &mut Vec<f32>) -> Result<()> {
        if self.inner.is_none() {
            out.extend_from_slice(input);
            return Ok(());
        }
        self.in_frames += (input.len() / 2) as u64;
        self.pending.extend_from_slice(input);
        self.run(out)
    }

    /// Mengeluarkan sisa cuplikan di akhir lagu.
    pub fn finish(&mut self, out: &mut Vec<f32>) -> Result<()> {
        if self.inner.is_none() {
            return Ok(());
        }
        let want = (self.in_frames * u64::from(self.to)).div_ceil(u64::from(self.from));
        while self.out_frames < want {
            let need = self.inner.as_ref().map_or(CHUNK, |r| r.input_frames_next()) * 2;
            self.pending.resize(need.max(self.pending.len()), 0.0);
            let start = out.len();
            let before = self.out_frames;
            self.run(out)?;
            let produced = self.out_frames - before;
            if self.out_frames > want {
                let keep = (want - before) as usize * 2;
                out.truncate(start + keep);
                self.out_frames = want;
            } else if produced == 0 && self.delay == 0 {
                break;
            }
        }
        Ok(())
    }

    fn run(&mut self, out: &mut Vec<f32>) -> Result<()> {
        let Some(r) = self.inner.as_mut() else {
            return Ok(());
        };
        let err = |e: String| AudioError::Decode(e);
        let mut used = 0;
        loop {
            let frames = r.input_frames_next();
            if self.pending.len() - used < frames * 2 {
                break;
            }
            let input = InterleavedSlice::new(&self.pending[used..used + frames * 2], 2, frames)
                .map_err(|e| err(e.to_string()))?;
            let cap = self.buf.len() / 2;
            let mut output =
                InterleavedSlice::new_mut(&mut self.buf, 2, cap).map_err(|e| err(e.to_string()))?;
            let (_, written) = r
                .process_into_buffer(&input, &mut output, None)
                .map_err(|e| err(e.to_string()))?;
            used += frames * 2;
            let skip = self.delay.min(written);
            self.delay -= skip;
            out.extend_from_slice(&self.buf[skip * 2..written * 2]);
            self.out_frames += (written - skip) as u64;
        }
        self.pending.drain(..used);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::StereoResampler;

    #[test]
    fn panjang_dan_bentuk_gelombang_terjaga() {
        for (from, to) in [
            (44_100u32, 48_000u32),
            (48_000, 44_100),
            (96_000, 48_000),
            (48_000, 48_000),
        ] {
            let n = from as usize; // satu detik
            let tone = |i: usize, rate: u32| {
                (i as f32 * 440.0 * std::f32::consts::TAU / rate as f32).sin() * 0.5
            };
            let input: Vec<f32> = (0..n)
                .flat_map(|i| [tone(i, from), tone(i, from)])
                .collect();
            let mut r = StereoResampler::new(from, to).unwrap();
            let mut out = Vec::new();
            for part in input.chunks(2 * 777) {
                r.process(part, &mut out).unwrap();
            }
            r.finish(&mut out).unwrap();
            assert_eq!(out.len() / 2, to as usize, "{from} -> {to}");
            let worst = (2_000..to as usize - 2_000)
                .map(|i| (out[i * 2] - tone(i, to)).abs())
                .fold(0.0f32, f32::max);
            assert!(worst < 0.005, "{from} -> {to}: selisih {worst}");
        }
    }
}
