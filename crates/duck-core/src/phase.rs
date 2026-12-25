//! Lines the bass up with the kick: a phase turn and a polarity switch, and a meter that tells
//! whether the lows of the two add up. No latency: the turn is an all-pass filter, not a delay.

use std::f32::consts::PI;

use crate::split::Lowpass;

/// The turn is exact here, around the fundamental of most basses. It is smaller below and grows
/// towards 180 degrees above, as in any all-pass.
pub const PHASE_HZ: f32 = 60.0;
/// Fade when the filter comes in or out and when the polarity flips, so nothing clicks.
const FADE_S: f32 = 0.02;
const GLIDE_S: f32 = 0.007;

pub struct Phase {
    sample_rate: f32,
    /// Degrees, gliding.
    angle: f32,
    coef: f32,
    /// How much of the output comes from the filter (0..1).
    wet: f32,
    /// 1, or -1 when inverted.
    sign: f32,
    state: [f32; 2],
    /// Nothing was played yet: start on the settings instead of fading to them.
    fresh: bool,
}

impl Phase {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate,
            angle: 0.0,
            coef: 1.0,
            wet: 0.0,
            sign: 1.0,
            state: [0.0; 2],
            fresh: true,
        }
    }

    pub fn reset(&mut self) {
        *self = Self::new(self.sample_rate);
    }

    /// Coefficient of a first-order all-pass that turns [`PHASE_HZ`] by `degrees`.
    fn coef(&self, degrees: f32) -> f32 {
        let (sin, cos) = (degrees.to_radians() / 2.0).sin_cos();
        let t = (PI * PHASE_HZ / self.sample_rate).tan();
        (t * cos - sin) / (t * cos + sin)
    }

    /// Turns by `degrees` (0..180), in place.
    pub fn process(&mut self, left: &mut [f32], right: &mut [f32], degrees: f32, invert: bool) {
        let wet = if degrees > 0.0 { 1.0 } else { 0.0 };
        let sign = if invert { -1.0 } else { 1.0 };
        if std::mem::take(&mut self.fresh) {
            (self.wet, self.sign) = (wet, sign);
            self.angle = degrees;
            self.coef = self.coef(degrees);
        }
        if self.wet == 0.0 && wet == 0.0 && self.sign == 1.0 && sign == 1.0 {
            return;
        }
        let n = left.len() as f32;
        let from = if self.wet == 0.0 && wet == 1.0 {
            // Nobody hears the filter yet: no need to glide.
            self.state = [0.0; 2];
            self.angle = degrees;
            self.coef(degrees)
        } else {
            self.coef
        };
        if wet == 1.0 && self.angle != degrees {
            self.angle +=
                (degrees - self.angle) * (1.0 - (-n / (GLIDE_S * self.sample_rate)).exp());
            if (degrees - self.angle).abs() < 0.05 {
                self.angle = degrees;
            }
        }
        if wet == 1.0 {
            self.coef = self.coef(self.angle);
        }
        let slope = (self.coef - from) / n;
        let step = 1.0 / (FADE_S * self.sample_rate);
        let mut c = from;
        for (l, r) in left.iter_mut().zip(right) {
            c += slope;
            self.wet += (wet - self.wet).clamp(-step, step);
            self.sign += (sign - self.sign).clamp(-2.0 * step, 2.0 * step);
            for (x, s) in [l, r].into_iter().zip(&mut self.state) {
                let y = c * *x + *s;
                *s = *x - c * y;
                *x = (*x + (y - *x) * self.wet) * self.sign;
            }
        }
    }
}

/// Whether two sounds push the same way below [`Match::HZ`]: 1 they add up, -1 they cancel.
/// Only counts where both sound at once, so a ducked bass or a long gap does not dilute it.
pub struct Match {
    low: Lowpass,
    decay: f32,
    /// Leaky sums of the product and of its size.
    sum: f32,
    size: f32,
}

impl Match {
    const HZ: f32 = 150.0;
    const MEMORY_S: f32 = 0.8;
    /// Both around -50 dB.
    const QUIET: f32 = 1e-5;

    pub fn new(sample_rate: f32) -> Self {
        Self {
            low: Lowpass::new(Self::HZ, sample_rate),
            decay: 1.0 / (Self::MEMORY_S * sample_rate),
            sum: 0.0,
            size: 0.0,
        }
    }

    #[inline]
    pub fn add(&mut self, a: f32, b: f32) {
        let [a, b] = self.low.run([a, b]);
        let p = a * b;
        self.sum += (p - self.sum) * self.decay;
        self.size += (p.abs() - self.size) * self.decay;
    }

    /// `None` while the two do not overlap.
    pub fn value(&self) -> Option<f32> {
        (self.size > Self::QUIET).then(|| (self.sum / self.size).clamp(-1.0, 1.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::TAU;

    fn sine(hz: f32, degrees: f32, n: usize, sr: f32) -> Vec<f32> {
        (0..n)
            .map(|i| ((TAU * hz * i as f32 / sr) + degrees.to_radians()).sin())
            .collect()
    }

    /// Level and lag in degrees of a sine at `hz` after the turn.
    fn turned(hz: f32, degrees: f32, invert: bool, sr: f32) -> (f32, f32) {
        let n = sr as usize;
        let mut l = sine(hz, 0.0, n, sr);
        let mut r = l.clone();
        let mut p = Phase::new(sr);
        for (l, r) in l.chunks_mut(32).zip(r.chunks_mut(32)) {
            p.process(l, r, degrees, invert);
        }
        assert_eq!(l, r);
        let (mut re, mut im) = (0f64, 0f64);
        for (i, v) in l.iter().enumerate().skip(n / 2) {
            let w = std::f64::consts::TAU * hz as f64 * i as f64 / sr as f64;
            re += *v as f64 * w.sin();
            im += *v as f64 * w.cos();
        }
        let scale = 2.0 / (n - n / 2) as f64;
        (
            (re.hypot(im) * scale) as f32,
            (-im.atan2(re).to_degrees()).rem_euclid(360.0) as f32,
        )
    }

    #[test]
    fn turns_the_fundamental_by_what_the_knob_says() {
        for sr in [44_100.0, 48_000.0, 192_000.0] {
            for degrees in [1.0, 45.0, 90.0, 135.0, 179.0] {
                let (_, lag) = turned(PHASE_HZ, degrees, false, sr);
                assert!((lag - degrees).abs() < 0.5, "{lag} not {degrees} at {sr}");
                let (_, lag) = turned(PHASE_HZ, degrees, true, sr);
                assert!((lag - degrees - 180.0).abs() < 0.5, "{lag}, inverted");
            }
        }
    }

    #[test]
    fn leaves_every_level_alone() {
        for hz in [30.0, 60.0, 200.0, 1000.0, 10_000.0] {
            for degrees in [10.0, 90.0, 180.0] {
                let (level, _) = turned(hz, degrees, false, 48_000.0);
                assert!((level - 1.0).abs() < 0.01, "{level} at {hz} Hz");
            }
        }
    }

    #[test]
    fn no_clicks_when_it_changes() {
        let sr = 48_000.0;
        let settings = [
            (0.0, false),
            (90.0, false),
            (180.0, false),
            (20.0, true),
            (0.0, true),
            (0.0, false),
        ];
        let mut l = sine(50.0, 0.0, 6 * 4800, sr);
        let mut r = l.clone();
        let mut p = Phase::new(sr);
        for (k, (l, r)) in l.chunks_mut(32).zip(r.chunks_mut(32)).enumerate() {
            let (degrees, invert) = settings[k * 32 / 4800];
            p.process(l, r, degrees, invert);
        }
        // The sine itself moves by 0.0065 a sample.
        let jump = l.windows(2).fold(0f32, |m, w| m.max((w[1] - w[0]).abs()));
        assert!(jump < 0.02, "{jump}");
        // Back at rest it is the input again, to the bit.
        assert_eq!(l[28_000..], sine(50.0, 0.0, 6 * 4800, sr)[28_000..]);
    }

    #[test]
    fn the_meter_tells_adding_from_cancelling() {
        let sr = 48_000.0;
        let of = |degrees: f32| {
            let mut m = Match::new(sr);
            let (a, b) = (sine(55.0, 0.0, 96_000, sr), sine(55.0, degrees, 96_000, sr));
            for i in 0..a.len() {
                // The kick is gone half of the time: that must not dilute the reading.
                let gate = if i / 6000 % 2 == 0 { 1.0 } else { 0.0 };
                m.add(a[i] * gate, b[i]);
            }
            m.value().unwrap()
        };
        assert!(of(0.0) > 0.95);
        assert!(of(180.0) < -0.95);
        assert!(of(90.0).abs() < 0.1);
        assert!(of(45.0) > 0.3 && of(135.0) < -0.3);
        assert_eq!(Match::new(sr).value(), None);
    }
}
