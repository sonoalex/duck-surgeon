//! The ducking engine. Works in small chunks so the gain maths runs over plain arrays.

use crate::curve::{warp, CurveTable};
use crate::detector::Detector;
use crate::phase::{Match, Phase};
use crate::scope::{Peaks, Scope, BINS};
use crate::split::Split;

/// Samples per chunk.
const CHUNK: usize = 32;
/// Stretch runs from 1/8 to 8 times.
pub(crate) const STRETCH_BASE: f32 = 8.0;
/// Fade when the band split is switched, so it never clicks.
const SPLIT_FADE_S: f32 = 0.02;

/// Curve warp for a Stretch value: above 0 the ducking lasts longer.
pub fn stretch_ratio(stretch: f32) -> f32 {
    STRETCH_BASE.powf(stretch)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trigger {
    /// Follows the host's beat position.
    Sync,
    /// Restarts at [`Engine::trigger`].
    Midi,
    /// Restarts at each kick in the sidechain.
    Audio,
}

#[derive(Debug, Clone, Copy)]
pub struct Settings {
    pub trigger: Trigger,
    /// Length of the curve in quarter notes.
    pub beats: f64,
    /// MIDI and Audio: repeat until the next trigger.
    pub repeat: bool,
    /// 0..1
    pub mix: f32,
    /// -1..1, see [`stretch_ratio`].
    pub stretch: f32,
    /// -0.5..0.5 of the curve's length; positive is later.
    pub shift: f32,
    /// Time the gain takes to settle after a jump.
    pub smooth_ms: f32,
    /// Duck only below this frequency.
    pub split_hz: Option<f32>,
    /// With the split on, hear only the ducked band.
    pub solo: bool,
    /// Turns the phase of your sound, in degrees at [`crate::phase::PHASE_HZ`] (0..180).
    pub phase: f32,
    /// Flips the polarity of your sound.
    pub invert: bool,
    /// Audio trigger threshold, linear.
    pub threshold: f32,
    pub bypass: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            trigger: Trigger::Sync,
            beats: 1.0,
            repeat: false,
            mix: 1.0,
            stretch: 0.0,
            shift: 0.0,
            smooth_ms: 2.0,
            split_hz: None,
            solo: false,
            phase: 0.0,
            invert: false,
            threshold: 0.03,
            bypass: false,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Transport {
    pub playing: bool,
    pub bpm: f64,
    /// Position of the first sample in quarter notes, if the host tells.
    pub beat: Option<f64>,
}

pub struct Engine {
    sample_rate: f32,
    detector: Detector,
    phase: Phase,
    lows: Match,
    split: Split,
    /// How much of the output comes from the band split (0..1).
    split_mix: f32,
    /// Cycles since the start (Sync) or the last trigger. `None`: nothing has triggered yet.
    pos: Option<f64>,
    /// Two one-pole stages.
    smooth: [f32; 2],
    last_bin: usize,
    peaks: Peaks,
}

impl Engine {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate,
            detector: Detector::new(sample_rate),
            phase: Phase::new(sample_rate),
            lows: Match::new(sample_rate),
            split: Split::new(sample_rate),
            split_mix: 0.0,
            pos: None,
            smooth: [1.0; 2],
            last_bin: usize::MAX,
            peaks: Peaks::default(),
        }
    }

    pub fn reset(&mut self) {
        self.detector.reset();
        self.phase.reset();
        self.lows = Match::new(self.sample_rate);
        self.split.reset();
        self.split_mix = 0.0;
        self.pos = None;
        self.smooth = [1.0; 2];
    }

    /// Restarts the curve at the next processed sample (MIDI mode).
    pub fn trigger(&mut self) {
        self.pos = Some(0.0);
    }

    /// Forgets the last trigger: call when the trigger mode changes.
    pub fn forget_trigger(&mut self) {
        self.pos = None;
        self.detector.reset();
    }

    /// Ducks `left` / `right` in place. All slices have the same length. Give `scope` only while
    /// somebody looks at it.
    #[allow(clippy::too_many_arguments)]
    pub fn process(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
        kick: Option<(&[f32], &[f32])>,
        set: &Settings,
        transport: Transport,
        table: &CurveTable,
        scope: Option<&Scope>,
    ) {
        let n = left.len();
        assert_eq!(n, right.len());
        if let Some((l, r)) = kick {
            assert!(l.len() == n && r.len() == n);
        }
        let bpm = if transport.bpm.is_finite() && transport.bpm > 0.0 {
            transport.bpm
        } else {
            120.0
        };
        let step = bpm / 60.0 / self.sample_rate as f64 / set.beats;
        if set.trigger == Trigger::Sync {
            self.pos = match (transport.playing, transport.beat) {
                (false, _) => None,
                (true, Some(beat)) if beat.is_finite() => Some(beat / set.beats),
                // No position from the host: run freely.
                (true, _) => Some(self.pos.unwrap_or(0.0)),
            };
        }

        let run = Run::new(set, step, self.sample_rate, table);
        let mut at = 0;
        // Samples the detector has read; one ahead of `at` right after a hit.
        let mut heard = 0;
        while at < n {
            let mut end = (at + CHUNK).min(n);
            let mut hit = false;
            if let (Trigger::Audio, Some((kl, kr))) = (set.trigger, kick) {
                if let Some(i) = self
                    .detector
                    .find(&kl[heard..end], &kr[heard..end], set.threshold)
                {
                    end = heard + i;
                    heard = end + 1;
                    hit = true;
                } else {
                    heard = end;
                }
            }
            let kick = kick.map(|(l, r)| (&l[at..end], &r[at..end]));
            self.chunk(&mut left[at..end], &mut right[at..end], kick, &run, scope);
            at = end;
            if hit {
                // The curve restarts on the very sample that fired.
                self.pos = Some(0.0);
            }
        }
        if let Some(scope) = scope {
            let phase = match self.pos {
                Some(p) if run.repeat => p.rem_euclid(1.0) as f32,
                Some(p) if p < 1.0 => p as f32,
                _ => -1.0,
            };
            scope.publish_lows(kick.and_then(|_| self.lows.value()));
            scope.publish(phase);
        }
    }

    fn chunk(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
        kick: Option<(&[f32], &[f32])>,
        run: &Run,
        scope: Option<&Scope>,
    ) {
        let n = left.len();
        if n == 0 {
            return;
        }
        let start = self.pos;
        let mut buf = [1f32; CHUNK];
        let gain = &mut buf[..n];
        if let Some(pos) = self.pos {
            run.curve(pos, gain);
            self.pos = Some(pos + run.step * n as f64);
        }
        self.smooth(gain, run.coef);

        // The display wants the sound from before the ducking too.
        let mut dry = [[0f32; CHUNK]; 2];
        if scope.is_some() {
            dry[0][..n].copy_from_slice(left);
            dry[1][..n].copy_from_slice(right);
        }
        self.phase.process(left, right, run.phase, run.invert);
        let split_target = if run.split_hz.is_some() { 1.0 } else { 0.0 };
        if self.split_mix == 0.0 && split_target == 0.0 {
            for ((l, r), g) in left.iter_mut().zip(right.iter_mut()).zip(&*gain) {
                *l *= g;
                *r *= g;
            }
        } else {
            self.split_bands(left, right, gain, run, split_target);
        }

        if let Some(scope) = scope {
            for i in 0..n {
                let p = &mut self.peaks;
                p.input.add(dry[0][i]);
                p.input.add(dry[1][i]);
                p.output.add(left[i]);
                p.output.add(right[i]);
                if let Some((l, r)) = kick {
                    p.kick.add(l[i]);
                    p.kick.add(r[i]);
                    self.lows.add(l[i] + r[i], left[i] + right[i]);
                }
                self.draw(start.map(|p| p + run.step * i as f64), run, scope);
            }
        }
    }

    /// Two one-pole stages: rounds off jumps, and lands exactly on the target.
    #[inline]
    fn smooth(&mut self, gain: &mut [f32], coef: f32) {
        let [mut a, mut b] = self.smooth;
        for g in gain {
            a += (*g - a) * coef;
            b += (a - b) * coef;
            if (*g - b).abs() < 1e-5 && (*g - a).abs() < 1e-5 {
                (a, b) = (*g, *g);
            }
            *g = b;
        }
        self.smooth = [a, b];
    }

    fn split_bands(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
        gain: &[f32],
        run: &Run,
        target: f32,
    ) {
        if let Some(hz) = run.split_hz {
            self.split.tune(hz);
        }
        let high = if run.solo { 0.0 } else { 1.0 };
        for ((l, r), &g) in left.iter_mut().zip(right.iter_mut()).zip(gain) {
            let (lo, hi) = self.split.run(*l, *r);
            self.split_mix += (target - self.split_mix).clamp(-run.split_step, run.split_step);
            let m = self.split_mix;
            *l += (lo[0] * g + hi[0] * high - *l * g) * m + *l * (g - 1.0);
            *r += (lo[1] * g + hi[1] * high - *r * g) * m + *r * (g - 1.0);
        }
        if self.split_mix == 0.0 {
            self.split.reset();
        }
    }

    /// Puts what was collected so far in the bins passed on the way to `pos`.
    #[inline]
    fn draw(&mut self, pos: Option<f64>, run: &Run, scope: &Scope) {
        let phase = match pos {
            Some(p) if run.repeat => p.rem_euclid(1.0),
            Some(p) if p < 1.0 => p,
            _ => {
                self.last_bin = usize::MAX;
                self.peaks = Peaks::default();
                return;
            }
        };
        let bin = ((phase * BINS as f64) as usize).min(BINS - 1);
        if bin == self.last_bin {
            return;
        }
        let passed = match self.last_bin {
            usize::MAX => 1,
            last => (bin + BINS - last) % BINS,
        };
        // A long way is a jump (a new trigger, a host loop), not samples that went by.
        let passed = if passed > BINS / 8 { 1 } else { passed };
        for k in 0..passed {
            scope.write((bin + BINS - k) % BINS, self.peaks);
        }
        self.last_bin = bin;
        self.peaks = Peaks::default();
    }
}

/// What stays the same during one call to [`Engine::process`].
struct Run<'a> {
    table: &'a CurveTable,
    /// Cycles per sample.
    step: f64,
    repeat: bool,
    mix: f32,
    ratio: f32,
    shift: f32,
    coef: f32,
    phase: f32,
    invert: bool,
    split_hz: Option<f32>,
    split_step: f32,
    solo: bool,
}

impl<'a> Run<'a> {
    fn new(set: &Settings, step: f64, sample_rate: f32, table: &'a CurveTable) -> Self {
        // Two stages settle in about four time constants.
        let tau = (set.smooth_ms * 0.001 * sample_rate / 4.0).max(0.01);
        let sync = set.trigger == Trigger::Sync;
        // In Sync the future is known: read the curve ahead by the smoothing's delay, so the
        // ducking sits exactly on the beat.
        let lead = if sync { 2.0 * tau * step as f32 } else { 0.0 };
        Self {
            table,
            step,
            repeat: sync || set.repeat,
            mix: if set.bypass { 0.0 } else { set.mix },
            ratio: stretch_ratio(set.stretch),
            shift: set.shift - lead,
            coef: 1.0 - (-1.0 / tau).exp(),
            phase: if set.bypass { 0.0 } else { set.phase },
            invert: set.invert && !set.bypass,
            split_hz: set.split_hz.filter(|_| !set.bypass),
            split_step: 1.0 / (SPLIT_FADE_S * sample_rate),
            solo: set.solo,
        }
    }

    /// The gain for samples from `pos` on.
    #[inline]
    fn curve(&self, pos: f64, gain: &mut [f32]) {
        let step = self.step as f32;
        if self.repeat {
            let start = (pos - self.shift as f64).rem_euclid(1.0) as f32;
            for (i, g) in gain.iter_mut().enumerate() {
                let p = start + i as f32 * step;
                *g = p - p.floor();
            }
        } else {
            let start = pos.min(4.0) as f32;
            for (i, g) in gain.iter_mut().enumerate() {
                let p = start + i as f32 * step;
                // A later start waits at the end of the curve, where the last one stopped.
                *g = if p < self.shift {
                    1.0
                } else {
                    (p - self.shift).min(1.0)
                };
            }
        }
        for g in gain.iter_mut() {
            *g = warp(*g, self.ratio);
        }
        for g in gain {
            *g = 1.0 - self.mix * (1.0 - self.table.at(*g));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::curve::{factory, CURVE_COUNT};

    fn peak(x: &[f32]) -> f32 {
        x.iter().fold(0.0, |m, v| m.max(v.abs()))
    }

    const SR: f32 = 48_000.0;
    const PLAY: Transport = Transport {
        playing: true,
        bpm: 120.0,
        beat: Some(0.0),
    };

    /// The gain over `n` samples from beat 0, in host blocks of `block` samples.
    fn gains(set: &Settings, curve: usize, n: usize, block: usize) -> Vec<f32> {
        let table = CurveTable::new(&factory(curve));
        let mut e = Engine::new(SR);
        let (mut l, mut r) = (vec![1.0; n], vec![1.0; n]);
        for (k, (l, r)) in l.chunks_mut(block).zip(r.chunks_mut(block)).enumerate() {
            let t = Transport {
                beat: Some((k * block) as f64 / 24_000.0),
                ..PLAY
            };
            e.process(l, r, None, set, t, &table, None);
        }
        l
    }

    #[test]
    fn sync_follows_the_curve_on_the_beat() {
        let shape = factory(3);
        let out = gains(&Settings::default(), 3, 96_000, 512);
        for i in (24_000 + 500..48_000 - 500).step_by(100) {
            let want = shape.eval((i % 24_000) as f32 / 24_000.0);
            assert!((out[i] - want).abs() < 0.01, "{} != {want} at {i}", out[i]);
        }
    }

    #[test]
    fn block_size_does_not_change_the_sound() {
        let set = Settings {
            split_hz: Some(150.0),
            ..Settings::default()
        };
        let a = gains(&set, 0, 48_000, 480);
        for block in [32, 160, 4800] {
            let b = gains(&set, 0, 48_000, block);
            let worst = a
                .iter()
                .zip(&b)
                .fold(0f32, |m, (a, b)| m.max((a - b).abs()));
            assert!(worst < 2e-3, "{worst} with blocks of {block}");
        }
    }

    #[test]
    fn no_clicks_in_any_curve() {
        for curve in 0..CURVE_COUNT {
            let out = gains(&Settings::default(), curve, 96_000, 256);
            let jump = out.windows(2).fold(0f32, |m, w| m.max((w[1] - w[0]).abs()));
            assert!(jump < 0.02, "curve {curve}: {jump} in one sample");
        }
    }

    #[test]
    fn untouched_when_it_should_be() {
        let x: Vec<f32> = (0..4800).map(|i| (i as f32 * 0.37).sin()).collect();
        let table = CurveTable::new(&factory(0));
        let quiet = Settings::default();
        let cases = [
            (Settings { mix: 0.0, ..quiet }, PLAY),
            (
                Settings {
                    bypass: true,
                    split_hz: Some(200.0),
                    phase: 90.0,
                    invert: true,
                    ..quiet
                },
                PLAY,
            ),
            (
                quiet,
                Transport {
                    playing: false,
                    ..PLAY
                },
            ),
            (
                Settings {
                    trigger: Trigger::Midi,
                    ..quiet
                },
                PLAY,
            ),
        ];
        for (set, t) in cases {
            let (mut l, mut r) = (x.clone(), x.clone());
            Engine::new(SR).process(&mut l, &mut r, None, &set, t, &table, None);
            assert!(l == x && r == x, "{set:?}");
        }
    }

    #[test]
    fn audio_trigger_ducks_right_after_the_kick() {
        let mut kick = vec![0.0; 48_000];
        for (i, v) in kick[10_000..].iter_mut().enumerate() {
            let t = i as f32 / SR;
            *v = (std::f32::consts::TAU * 60.0 * t).sin() * (-t / 0.1).exp();
        }
        let set = Settings {
            trigger: Trigger::Audio,
            ..Settings::default()
        };
        let table = CurveTable::new(&factory(1));
        let (mut l, mut r) = (vec![1.0; 48_000], vec![1.0; 48_000]);
        let mut e = Engine::new(SR);
        e.process(
            &mut l,
            &mut r,
            Some((&kick, &kick)),
            &set,
            PLAY,
            &table,
            None,
        );
        assert!(l[..10_000].iter().all(|&v| v == 1.0));
        let ducked = l.iter().position(|&v| v < 0.1).unwrap() - 10_000;
        assert!(ducked < 150, "ducked after {ducked} samples");
        // One shot: it recovers and stays.
        assert!(l[40_000..].iter().all(|&v| v == 1.0));
    }

    #[test]
    fn split_leaves_the_highs_alone() {
        let table = CurveTable::new(&factory(5));
        let set = Settings {
            split_hz: Some(200.0),
            ..Settings::default()
        };
        let mut level = [0f32; 2];
        for (k, hz) in [50.0, 3100.0].into_iter().enumerate() {
            let mut l: Vec<f32> = (0..24_000)
                .map(|i| (std::f32::consts::TAU * hz * i as f32 / SR).sin())
                .collect();
            let mut r = l.clone();
            Engine::new(SR).process(&mut l, &mut r, None, &set, PLAY, &table, None);
            level[k] = peak(&l[4000..11_000]);
        }
        assert!(level[0] < 0.01, "lows at {}", level[0]);
        assert!(level[1] > 0.99, "highs at {}", level[1]);
    }

    #[test]
    fn scope_shows_input_and_output() {
        let scope = Scope::default();
        let table = CurveTable::new(&factory(5));
        let (mut l, mut r) = (vec![0.5; 30_000], vec![0.5; 30_000]);
        Engine::new(SR).process(
            &mut l,
            &mut r,
            None,
            &Settings::default(),
            PLAY,
            &table,
            Some(&scope),
        );
        for bin in 0..BINS {
            assert_eq!(scope.peaks(bin).input.hi, 0.5, "bin {bin}");
        }
        assert!(scope.peaks(BINS / 4).output.hi < 0.01);
        assert!(scope.peaks(BINS * 3 / 4).output.hi > 0.49);
    }

    /// The display draws the real waveform, each half on its own side, in the right place.
    #[test]
    fn scope_keeps_the_waveform() {
        let scope = Scope::default();
        let table = CurveTable::new(&factory(5));
        let wave = |i: usize| (std::f32::consts::TAU * i as f32 / 2400.0).sin();
        let mut l: Vec<f32> = (0..30_000).map(wave).collect();
        let mut r = l.clone();
        let mut e = Engine::new(SR);
        let set = Settings::default();
        e.process(&mut l, &mut r, None, &set, PLAY, &table, Some(&scope));
        for bin in 0..BINS {
            let want = wave(bin * 24_000 / BINS);
            let got = scope.peaks(bin).input;
            assert!(
                (got.hi - want.max(0.0)).abs() < 0.07,
                "{got:?} {want} {bin}"
            );
            assert!(
                (got.lo - want.min(0.0)).abs() < 0.07,
                "{got:?} {want} {bin}"
            );
        }
    }

    /// The meter hears what comes out, so the controls move it.
    #[test]
    fn invert_turns_cancelling_into_adding() {
        let table = CurveTable::new(&factory(0));
        let wave = |sign: f32| -> Vec<f32> {
            (0..48_000)
                .map(|i| sign * (std::f32::consts::TAU * 55.0 * i as f32 / SR).sin())
                .collect()
        };
        for (invert, want) in [(false, -1.0), (true, 1.0)] {
            let (kick, mut l, mut r) = (wave(1.0), wave(-1.0), wave(-1.0));
            let scope = Scope::default();
            let set = Settings {
                invert,
                ..Settings::default()
            };
            let k = Some((&kick[..], &kick[..]));
            Engine::new(SR).process(&mut l, &mut r, k, &set, PLAY, &table, Some(&scope));
            assert!((scope.lows().unwrap() - want).abs() < 0.05);
        }
    }

    #[test]
    fn hostile_values_stay_finite() {
        let table = CurveTable::new(&factory(0));
        for (bpm, beat) in [(f64::NAN, f64::NAN), (0.0, -3.7), (1e6, 1e12), (-5.0, 0.0)] {
            let t = Transport {
                playing: true,
                bpm,
                beat: Some(beat),
            };
            let (mut l, mut r) = (vec![1.0; 1000], vec![1.0; 1000]);
            Engine::new(SR).process(&mut l, &mut r, None, &Settings::default(), t, &table, None);
            assert!(l.iter().all(|v| (0.0..=1.0).contains(v)), "{bpm} {beat}");
        }
    }
}
