//! Custom widgets for the Duck Surgeon editor.

pub mod curve_view;
pub mod knob;
pub mod logo;
pub mod lows;
#[cfg(feature = "demo")]
pub mod snapshot;
pub mod theme;
pub mod thumb;

pub use curve_view::CurveView;
pub use knob::Knob;
pub use logo::Logo;
pub use lows::Lows;
pub use thumb::Thumb;

use duck_core::{curve::warp, stretch_ratio, Shape};

use crate::DuckParams;

/// Where a curve is drawn: Stretch and Shift move it over the cycle.
#[derive(Clone, Copy)]
pub struct Placement {
    ratio: f32,
    shift: f32,
    /// The curve comes round again (Sync and Loop).
    wraps: bool,
}

impl Placement {
    pub fn of(params: &DuckParams) -> Self {
        let set = params.settings();
        Self {
            ratio: stretch_ratio(set.stretch),
            shift: set.shift,
            wraps: set.trigger == duck_core::Trigger::Sync || set.repeat,
        }
    }

    /// Position in the curve for a position in the cycle.
    pub fn to_curve(self, x: f32) -> f32 {
        let x = x - self.shift;
        let x = if (0.0..=1.0).contains(&x) {
            x
        } else if self.wraps {
            x.rem_euclid(1.0)
        } else {
            // Before a late start the gain waits where the last curve ended.
            1.0
        };
        warp(x, self.ratio)
    }

    /// Position in the cycle for a position in the curve; outside 0..1 when it is cut off.
    pub fn to_cycle(self, x: f32) -> f32 {
        let x = warp(x, 1.0 / self.ratio) + self.shift;
        if self.wraps && !(0.0..=1.0).contains(&x) {
            x.rem_euclid(1.0)
        } else {
            x
        }
    }

    pub fn gain(self, shape: &Shape, x: f32) -> f32 {
        shape.eval(self.to_curve(x))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placement_goes_both_ways() {
        for (stretch, shift) in [(0.0, 0.0), (0.7, 0.0), (-0.5, 0.2), (0.3, -0.4)] {
            let p = Placement {
                ratio: stretch_ratio(stretch),
                shift,
                wraps: true,
            };
            for i in 1..20 {
                let x = i as f32 / 20.0;
                assert!((p.to_curve(p.to_cycle(x)) - x).abs() < 1e-3);
            }
        }
    }
}
