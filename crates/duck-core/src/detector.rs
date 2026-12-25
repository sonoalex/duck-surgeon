//! Kick detector for the sidechain: fires on the sample where a hit starts, with no look-ahead.

/// A new hit must be this much louder than the recent level.
const RISE: f32 = 2.0;
/// The level has to come back under this ratio before the next hit counts.
const REARM: f32 = 1.3;
/// Shortest time between hits.
const HOLDOFF_S: f32 = 0.07;

pub struct Detector {
    env: f32,
    recent: f32,
    env_decay: f32,
    recent_coef: f32,
    armed: bool,
    wait: u32,
    holdoff: u32,
}

impl Detector {
    pub fn new(sample_rate: f32) -> Self {
        let decay = |seconds: f32| (-1.0 / (seconds * sample_rate)).exp();
        Self {
            env: 0.0,
            recent: 0.0,
            // Slow enough to bridge the zero crossings of a 40 Hz kick.
            env_decay: decay(0.03),
            recent_coef: 1.0 - decay(0.08),
            armed: true,
            wait: 0,
            holdoff: (HOLDOFF_S * sample_rate) as u32,
        }
    }

    pub fn reset(&mut self) {
        (self.env, self.recent, self.armed, self.wait) = (0.0, 0.0, true, 0);
    }

    /// Reads samples up to and including the first hit, and returns its index.
    #[inline]
    pub fn find(&mut self, left: &[f32], right: &[f32], threshold: f32) -> Option<usize> {
        for (i, (l, r)) in left.iter().zip(right).enumerate() {
            let x = l.abs().max(r.abs());
            self.env = x.max(self.env * self.env_decay);
            self.recent += (self.env - self.recent) * self.recent_coef;
            self.wait = self.wait.saturating_sub(1);
            if self.env < self.recent * REARM || self.env < threshold * 0.5 {
                self.armed = true;
            }
            if self.armed && self.wait == 0 && self.env > threshold && self.env > self.recent * RISE
            {
                self.armed = false;
                self.wait = self.holdoff;
                return Some(i);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::TAU;

    const SR: f32 = 48_000.0;

    /// A kick with no click at all: the hardest one to catch early.
    fn kick(t: f32, decay: f32) -> f32 {
        if t < 0.0 {
            return 0.0;
        }
        let phase = 50.0 * t + 150.0 * 0.03 * (1.0 - (-t / 0.03).exp());
        (TAU * phase).sin() * (-t / decay).exp()
    }

    fn hits(signal: &[f32]) -> Vec<usize> {
        let mut d = Detector::new(SR);
        let mut found = Vec::new();
        let mut at = 0;
        while let Some(i) = d.find(&signal[at..], &signal[at..], 0.03) {
            found.push(at + i);
            at += i + 1;
        }
        found
    }

    #[test]
    fn every_kick_once_and_on_time() {
        for decay in [0.05, 0.15, 0.3] {
            for gain in [0.2, 1.0] {
                // An uneven pattern.
                let starts = [0.1f32, 0.6, 0.85, 1.5, 2.0];
                let x: Vec<f32> = (0..(2.6 * SR) as usize)
                    .map(|i| {
                        let t = i as f32 / SR;
                        gain * starts.iter().map(|s| kick(t - s, decay)).sum::<f32>()
                    })
                    .collect();
                let found = hits(&x);
                assert_eq!(found.len(), starts.len(), "decay {decay} gain {gain}");
                // A kick on top of a long tail has to rise above it first.
                let limit = if decay > 0.2 { 0.0015 } else { 0.0005 };
                for (f, s) in found.iter().zip(starts) {
                    let late = *f as f32 / SR - s;
                    assert!((0.0..limit).contains(&late), "{} ms late", late * 1e3);
                }
            }
        }
    }

    #[test]
    fn noise_floor_never_fires() {
        let x: Vec<f32> = (0..96_000)
            .map(|i| 0.01 * (i as f32 * 12.9898).sin())
            .collect();
        assert!(hits(&x).is_empty());
    }
}
