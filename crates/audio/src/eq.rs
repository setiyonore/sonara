use std::f32::consts::PI;

/// Frekuensi tengah tiap pita equalizer dalam Hz.
pub const EQ_BANDS: [f32; 10] = [
    31.0, 62.0, 125.0, 250.0, 500.0, 1_000.0, 2_000.0, 4_000.0, 8_000.0, 16_000.0,
];

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct EqSettings {
    pub enabled: bool,
    /// Penguatan tiap pita dalam dB, dibatasi ke -12..12.
    pub gains: [f32; 10],
}

#[derive(Clone, Copy, Default)]
struct Biquad {
    b: [f32; 3],
    a: [f32; 2],
    z: [[f32; 2]; 2],
}

impl Biquad {
    /// Filter peaking dari "Audio EQ Cookbook" (Robert Bristow-Johnson).
    fn set_peaking(&mut self, rate: f32, freq: f32, gain_db: f32) {
        const Q: f32 = 1.414;
        let amp = 10f32.powf(gain_db / 40.0);
        let w = 2.0 * PI * freq / rate;
        let alpha = w.sin() / (2.0 * Q);
        let a0 = 1.0 + alpha / amp;
        self.b = [
            (1.0 + alpha * amp) / a0,
            -2.0 * w.cos() / a0,
            (1.0 - alpha * amp) / a0,
        ];
        self.a = [-2.0 * w.cos() / a0, (1.0 - alpha / amp) / a0];
    }

    #[inline]
    fn run(&mut self, ch: usize, x: f32) -> f32 {
        let z = &mut self.z[ch];
        let y = self.b[0] * x + z[0];
        z[0] = self.b[1] * x - self.a[0] * y + z[1];
        z[1] = self.b[2] * x - self.a[1] * y;
        y
    }
}

pub(crate) struct Equalizer {
    rate: f32,
    settings: EqSettings,
    bands: [Biquad; 10],
    active: [bool; 10],
    preamp: f32,
}

impl Equalizer {
    pub fn new(rate: u32) -> Self {
        Self {
            rate: rate as f32,
            settings: EqSettings::default(),
            bands: Default::default(),
            active: [false; 10],
            preamp: 1.0,
        }
    }

    pub fn set(&mut self, settings: EqSettings) {
        self.settings = settings;
        let mut top = 0f32;
        for (i, freq) in EQ_BANDS.iter().enumerate() {
            let gain = settings.gains[i].clamp(-12.0, 12.0);
            self.active[i] = gain.abs() > 0.05 && *freq < self.rate * 0.48;
            if self.active[i] {
                self.bands[i].set_peaking(self.rate, *freq, gain);
                top = top.max(gain);
            } else {
                self.bands[i].z = Default::default();
            }
        }
        // Turunkan semuanya sebesar penguatan tertinggi supaya tidak pecah.
        self.preamp = 10f32.powf(-top / 20.0);
    }

    pub fn process(&mut self, buf: &mut [f32]) {
        if !self.settings.enabled || !self.active.contains(&true) {
            return;
        }
        for frame in buf.as_chunks_mut::<2>().0 {
            for (ch, s) in frame.iter_mut().enumerate() {
                let mut x = *s * self.preamp;
                for (band, on) in self.bands.iter_mut().zip(self.active) {
                    if on {
                        x = band.run(ch, x);
                    }
                }
                *s = x;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn level(eq: &mut Equalizer, freq: f32) -> f32 {
        let mut buf: Vec<f32> = (0..48_000)
            .flat_map(|i| {
                let s = (i as f32 * freq * 2.0 * PI / 48_000.0).sin() * 0.25;
                [s, s]
            })
            .collect();
        eq.process(&mut buf);
        buf[48_000..].iter().fold(0f32, |m, s| m.max(s.abs())) / 0.25
    }

    #[test]
    fn pita_yang_dinaikkan_lebih_keras_dari_yang_lain() {
        let mut eq = Equalizer::new(48_000);
        let mut gains = [0.0; 10];
        gains[5] = 6.0;
        eq.set(EqSettings {
            enabled: true,
            gains,
        });
        let (mid, low) = (level(&mut eq, 1_000.0), level(&mut eq, 62.0));
        assert!(
            (mid - 1.0).abs() < 0.03,
            "puncak dikompensasi preamp: {mid}"
        );
        assert!((low - 0.501).abs() < 0.03, "pita lain turun 6 dB: {low}");
    }

    #[test]
    fn mati_berarti_tidak_mengubah_apa_pun() {
        let mut eq = Equalizer::new(48_000);
        eq.set(EqSettings {
            enabled: false,
            gains: [12.0; 10],
        });
        let mut buf = [0.1, -0.2, 0.3, -0.4];
        eq.process(&mut buf);
        assert_eq!(buf, [0.1, -0.2, 0.3, -0.4]);
    }
}
