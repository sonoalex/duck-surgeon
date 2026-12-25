//! Fit to kick: how far to stretch the curve so the ducking lasts as long as the kick.

use crate::curve::{warp, CurveTable};
use crate::engine::{stretch_ratio, STRETCH_BASE};

/// The kick counts as over once it stays under this share of its peak (-20 dB).
const OVER: f32 = 0.1;
/// Quieter than this is no kick (-50 dBFS).
const SILENT: f32 = 0.003;

/// The Stretch value (-1..1) that puts the middle of the curve's recovery where the kick ends.
/// `kick` is its level over one cycle and `shift` the current Shift. `None` without a kick, or
/// when the curve never recovers.
pub fn stretch_for_kick(kick: &[f32], table: &CurveTable, shift: f32) -> Option<f32> {
    let peak = kick.iter().copied().fold(0.0, f32::max);
    if peak < SILENT {
        return None;
    }
    let last = kick.iter().rposition(|&v| v > peak * OVER)?;
    let end = ((last + 1) as f32 / kick.len() as f32 - shift).clamp(0.02, 0.95);

    // Last upward crossing of the middle, on the curve before stretching.
    const N: usize = 1024;
    let y = |i: usize| table.at(i as f32 / N as f32);
    let (lo, hi) = (0..=N).fold((1f32, 0f32), |(lo, hi), i| (lo.min(y(i)), hi.max(y(i))));
    if hi - lo < 0.05 {
        return None;
    }
    let mid = 0.5 * (lo + hi);
    let at = (1..=N).rev().find(|&i| y(i - 1) < mid && y(i) >= mid)? as f32 / N as f32;
    if at >= 1.0 {
        return None;
    }

    // warp(end, w) = at, solved for w.
    let w = end * (1.0 - at) / (at * (1.0 - end));
    let stretch = (w.ln() / STRETCH_BASE.ln()).clamp(-1.0, 1.0);
    debug_assert!(warp(end, stretch_ratio(stretch)).is_finite());
    Some(stretch)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::curve::factory;

    #[test]
    fn the_curve_recovers_where_the_kick_ends() {
        let table = CurveTable::new(&factory(3));
        for end in [0.2f32, 0.35, 0.6] {
            let kick: Vec<f32> = (0..512)
                .map(|i| if (i as f32) < end * 512.0 { 0.8 } else { 0.01 })
                .collect();
            let s = stretch_for_kick(&kick, &table, 0.0).unwrap();
            let gain = table.at(warp(end, stretch_ratio(s)));
            assert!((gain - 0.5).abs() < 0.03, "gain {gain} at the end {end}");
        }
    }

    #[test]
    fn nothing_to_fit() {
        let table = CurveTable::new(&factory(0));
        assert_eq!(stretch_for_kick(&[0.0; 512], &table, 0.0), None);
        // A trim curve never comes back up.
        let trim = CurveTable::new(&factory(10));
        assert_eq!(stretch_for_kick(&[0.5; 512], &trim, 0.0), None);
    }
}
