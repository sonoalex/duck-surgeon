//! What the display shows: the waveform of the input, the output and the kick at each point of the
//! curve's cycle. The waveform therefore stands still under the curve.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

/// Fine enough for one bin per pixel.
pub const BINS: usize = 2048;

/// The lowest and highest sample of a stretch of sound, reaching to zero.
#[derive(Default, Clone, Copy, PartialEq, Debug)]
pub struct Range {
    pub lo: f32,
    pub hi: f32,
}

impl Range {
    #[inline]
    pub(crate) fn add(&mut self, v: f32) {
        self.lo = self.lo.min(v);
        self.hi = self.hi.max(v);
    }

    pub fn peak(self) -> f32 {
        self.hi.max(-self.lo)
    }
}

struct Lane(Box<[[AtomicU32; 2]]>);

impl Lane {
    fn new() -> Self {
        Self((0..BINS).map(|_| Default::default()).collect())
    }
    fn set(&self, i: usize, v: Range) {
        self.0[i][0].store(v.lo.to_bits(), Ordering::Relaxed);
        self.0[i][1].store(v.hi.to_bits(), Ordering::Relaxed);
    }
    fn get(&self, i: usize) -> Range {
        let at = |k: usize| f32::from_bits(self.0[i][k].load(Ordering::Relaxed));
        Range {
            lo: at(0),
            hi: at(1),
        }
    }
}

/// Written by the audio thread, read by the editor, without locks.
pub struct Scope {
    input: Lane,
    output: Lane,
    kick: Lane,
    phase: AtomicU32,
    /// See [`crate::phase::Match`]; NaN while there is nothing to compare.
    lows: AtomicU32,
    frame: AtomicU32,
    /// Asks the audio thread to forget the old picture (the cycle length changed).
    clear: AtomicBool,
}

impl Default for Scope {
    fn default() -> Self {
        Self {
            input: Lane::new(),
            output: Lane::new(),
            kick: Lane::new(),
            phase: AtomicU32::new((-1f32).to_bits()),
            lows: AtomicU32::new(f32::NAN.to_bits()),
            frame: AtomicU32::new(0),
            clear: AtomicBool::new(false),
        }
    }
}

/// A few samples of each signal.
#[derive(Default, Clone, Copy)]
pub struct Peaks {
    pub input: Range,
    pub output: Range,
    pub kick: Range,
}

impl Scope {
    pub(crate) fn write(&self, bin: usize, p: Peaks) {
        self.input.set(bin, p.input);
        self.output.set(bin, p.output);
        self.kick.set(bin, p.kick);
    }

    /// Publishes the playhead (negative: not running).
    pub(crate) fn publish(&self, phase: f32) {
        let clear = self.clear.swap(false, Ordering::Relaxed);
        if clear {
            for i in 0..BINS {
                self.write(i, Peaks::default());
            }
        }
        let before = f32::from_bits(self.phase.swap(phase.to_bits(), Ordering::Relaxed));
        // While nothing moves the window has nothing to redraw.
        if clear || before != phase {
            self.frame.fetch_add(1, Ordering::Release);
        }
    }

    pub(crate) fn publish_lows(&self, v: Option<f32>) {
        self.lows
            .store(v.unwrap_or(f32::NAN).to_bits(), Ordering::Relaxed);
    }
    /// Whether the lows of the kick and the output add up (1) or cancel (-1).
    pub fn lows(&self) -> Option<f32> {
        let v = f32::from_bits(self.lows.load(Ordering::Relaxed));
        (!v.is_nan()).then_some(v)
    }

    pub fn request_clear(&self) {
        self.clear.store(true, Ordering::Relaxed);
    }

    /// Changes whenever there is something new to draw.
    pub fn frame(&self) -> u32 {
        self.frame.load(Ordering::Acquire)
    }
    pub fn phase(&self) -> Option<f32> {
        let p = f32::from_bits(self.phase.load(Ordering::Relaxed));
        (p >= 0.0).then_some(p)
    }
    pub fn peaks(&self, bin: usize) -> Peaks {
        Peaks {
            input: self.input.get(bin),
            output: self.output.get(bin),
            kick: self.kick.get(bin),
        }
    }
    /// The kick's level over the cycle.
    pub fn kick(&self) -> Vec<f32> {
        (0..BINS).map(|i| self.kick.get(i).peak()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stopped_song_asks_for_no_redraw() {
        let s = Scope::default();
        s.publish(0.5);
        s.publish(-1.0);
        let frame = s.frame();
        s.publish(-1.0);
        assert_eq!(s.frame(), frame);
        s.request_clear();
        s.publish(-1.0);
        assert_ne!(s.frame(), frame);
    }
}
