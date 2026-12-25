//! Linkwitz-Riley (24 dB/oct) band split. The two bands add up flat, so the sound is not
//! coloured at the crossover while nothing is ducked.

use std::f64::consts::{PI, SQRT_2};

/// Second-order Butterworth state-variable filter, stereo.
#[derive(Default, Clone, Copy)]
struct Svf {
    a: [f64; 2],
    b: [f64; 2],
}

impl Svf {
    /// Low-pass and high-pass outputs.
    #[inline(always)]
    fn run(&mut self, x: [f64; 2], c: &Coefs) -> ([f64; 2], [f64; 2]) {
        let (mut lo, mut hi) = ([0.0; 2], [0.0; 2]);
        for ch in 0..2 {
            let h = (x[ch] - (SQRT_2 + c.g) * self.a[ch] - self.b[ch]) * c.d;
            let v1 = c.g * h;
            let band = v1 + self.a[ch];
            self.a[ch] = band + v1;
            let v2 = c.g * band;
            let low = v2 + self.b[ch];
            self.b[ch] = low + v2;
            (lo[ch], hi[ch]) = (low, h);
        }
        (lo, hi)
    }
}

#[derive(Clone, Copy)]
struct Coefs {
    g: f64,
    d: f64,
}

impl Coefs {
    fn new(hz: f32, sample_rate: f32) -> Self {
        let g = (PI * (hz as f64 / sample_rate as f64).min(0.49)).tan();
        Self {
            g,
            d: 1.0 / (1.0 + SQRT_2 * g + g * g),
        }
    }
}

/// Second-order low-pass for two channels.
pub(crate) struct Lowpass {
    coefs: Coefs,
    svf: Svf,
}

impl Lowpass {
    pub fn new(hz: f32, sample_rate: f32) -> Self {
        Self {
            coefs: Coefs::new(hz, sample_rate),
            svf: Svf::default(),
        }
    }

    #[inline(always)]
    pub fn run(&mut self, x: [f32; 2]) -> [f32; 2] {
        let (low, _) = self.svf.run(x.map(f64::from), &self.coefs);
        low.map(|v| v as f32)
    }
}

pub struct Split {
    sample_rate: f32,
    hz: f32,
    coefs: Coefs,
    stages: [Svf; 3],
}

impl Split {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate,
            hz: 150.0,
            coefs: Coefs::new(150.0, sample_rate),
            stages: [Svf::default(); 3],
        }
    }

    pub fn reset(&mut self) {
        self.stages = [Svf::default(); 3];
    }

    /// Glides towards `hz`; call once per chunk.
    pub fn tune(&mut self, hz: f32) {
        if self.hz != hz {
            let next = self.hz * (hz / self.hz).powf(0.1);
            self.hz = if (next / hz - 1.0).abs() < 1e-3 {
                hz
            } else {
                next
            };
            self.coefs = Coefs::new(self.hz, self.sample_rate);
        }
    }

    /// The low and high bands of one stereo sample.
    #[inline(always)]
    pub fn run(&mut self, l: f32, r: f32) -> ([f32; 2], [f32; 2]) {
        let c = self.coefs;
        let (lo, hi) = self.stages[0].run([l as f64, r as f64], &c);
        let (lo, _) = self.stages[1].run(lo, &c);
        let (_, hi) = self.stages[2].run(hi, &c);
        (lo.map(|v| v as f32), hi.map(|v| v as f32))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Output level of (low, high, sum) for a sine at `hz` with the split at 200 Hz.
    fn response(hz: f32) -> (f32, f32, f32) {
        let mut s = Split::new(48_000.0);
        while s.hz != 200.0 {
            s.tune(200.0);
        }
        let mut peak = (0f32, 0f32, 0f32);
        for i in 0..96_000 {
            let x = (std::f32::consts::TAU * hz * i as f32 / 48_000.0).sin();
            let (lo, hi) = s.run(x, x);
            if i > 48_000 {
                peak.0 = peak.0.max(lo[0].abs());
                peak.1 = peak.1.max(hi[0].abs());
                peak.2 = peak.2.max((lo[0] + hi[0]).abs());
            }
        }
        peak
    }

    #[test]
    fn bands_add_up_flat_and_separate() {
        for hz in [40.0, 100.0, 200.0, 400.0, 2000.0] {
            let sum = response(hz).2;
            assert!((sum - 1.0).abs() < 0.01, "{sum} at {hz} Hz");
        }
        assert!(response(50.0).1 < 0.005);
        assert!(response(800.0).0 < 0.005);
    }
}
