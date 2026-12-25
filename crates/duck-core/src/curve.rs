//! Ducking curves: editable nodes, baked into a table for the audio thread.

use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU32, Ordering};

pub const CURVE_COUNT: usize = 16;
/// Segments in a baked table.
const TABLE: usize = 2048;
/// Most nodes in one curve.
pub const MAX_NODES: usize = 24;
/// Smallest distance between two nodes.
pub const MIN_GAP: f32 = 0.004;

/// A point of the curve. `bend` shapes the segment that leaves it: 0 is a straight line,
/// positive starts slow, negative starts fast.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Node {
    pub x: f32,
    /// Gain, 0 (silent) to 1 (untouched).
    pub y: f32,
    pub bend: f32,
}

/// Bends 0..1 onto itself with one division: `w` above 1 starts slow, below 1 starts fast.
#[inline]
pub fn warp(t: f32, w: f32) -> f32 {
    t / (t + (1.0 - t) * w)
}

/// Nodes in time order; the first is at x = 0 and the last at x = 1.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Shape(pub Vec<Node>);

impl Shape {
    fn new(points: &[(f32, f32, f32)]) -> Self {
        Self(
            points
                .iter()
                .map(|&(x, y, bend)| Node { x, y, bend })
                .collect(),
        )
    }

    /// Whether this is a usable curve (it may come from a damaged project).
    pub fn is_valid(&self) -> bool {
        let n = &self.0;
        (2..=MAX_NODES).contains(&n.len())
            && n[0].x == 0.0
            && n[n.len() - 1].x == 1.0
            && n.windows(2).all(|w| w[0].x <= w[1].x)
            && n.iter()
                .all(|n| (0.0..=1.0).contains(&n.y) && (-1.0..=1.0).contains(&n.bend))
    }

    /// Index of the segment that holds `x`.
    pub fn segment(&self, x: f32) -> usize {
        self.0
            .iter()
            .rposition(|n| n.x <= x)
            .unwrap_or(0)
            .min(self.0.len() - 2)
    }

    pub fn eval(&self, x: f32) -> f32 {
        let i = self.segment(x);
        let (a, b) = (self.0[i], self.0[i + 1]);
        let width = b.x - a.x;
        if width <= 0.0 {
            return b.y;
        }
        let t = ((x - a.x) / width).clamp(0.0, 1.0);
        a.y + (b.y - a.y) * warp(t, 16f32.powf(a.bend))
    }

    /// Adds a node on the curve at `x`; returns its index, or `None` if there is no room.
    pub fn insert(&mut self, x: f32, y: f32) -> Option<usize> {
        let i = self.segment(x);
        let room = x - self.0[i].x >= MIN_GAP && self.0[i + 1].x - x >= MIN_GAP;
        if !room || self.0.len() >= MAX_NODES {
            return None;
        }
        let y = y.clamp(0.0, 1.0);
        self.0.insert(i + 1, Node { x, y, bend: 0.0 });
        Some(i + 1)
    }

    /// Moves a node between its neighbours. The end nodes only move up and down.
    pub fn move_node(&mut self, i: usize, x: f32, y: f32) {
        let last = self.0.len() - 1;
        if i > 0 && i < last {
            let (lo, hi) = (self.0[i - 1].x + MIN_GAP, self.0[i + 1].x - MIN_GAP);
            if lo <= hi {
                self.0[i].x = x.clamp(lo, hi);
            }
        }
        self.0[i].y = y.clamp(0.0, 1.0);
    }

    /// Removes a node; the end nodes stay.
    pub fn remove(&mut self, i: usize) -> bool {
        let inner = i > 0 && i + 1 < self.0.len();
        if inner {
            self.0.remove(i);
        }
        inner
    }
}

/// A baked curve. The editor writes it while the audio thread reads it: entries are atomic, and
/// a read that mixes an old and a new curve for one block is smoothed by the engine.
pub struct CurveTable(Box<[AtomicU32]>);

impl CurveTable {
    pub fn new(shape: &Shape) -> Self {
        let table = Self((0..=TABLE).map(|_| AtomicU32::new(0)).collect());
        table.bake(shape);
        table
    }

    pub fn bake(&self, shape: &Shape) {
        for (i, v) in self.0.iter().enumerate() {
            let y = shape.eval(i as f32 / TABLE as f32);
            v.store(y.to_bits(), Ordering::Relaxed);
        }
    }

    /// Gain at `x` (0..1), linearly interpolated.
    #[inline]
    pub fn at(&self, x: f32) -> f32 {
        let p = x * TABLE as f32;
        // `min` also keeps the index in range for NaN, which casts to 0.
        let i = (p as usize).min(TABLE - 1);
        let a = f32::from_bits(self.0[i].load(Ordering::Relaxed));
        let b = f32::from_bits(self.0[i + 1].load(Ordering::Relaxed));
        a + (b - a) * (p - i as f32)
    }
}

/// Name and purpose of each factory curve. The order is frozen: projects store the index.
pub const CURVES: [(&str, &str); CURVE_COUNT] = [
    ("Pump", "Classic pump"),
    ("Tight", "Short and clean"),
    ("Snap", "Out of the way of a click"),
    ("Smooth", "Rounded, no audible edge"),
    ("Deep", "Long hold for long kicks"),
    ("Gate", "Hard on and off"),
    ("Swell", "Late, rising groove"),
    ("Soft", "Only dips, never silent"),
    ("Sub Round", "Sub bass, medium fade"),
    ("Sub Long", "Sub bass, long fade"),
    ("Trim Short", "Cuts the tail of a kick"),
    ("Trim Long", "Cuts a long tail"),
    ("Suck", "Reverse pump"),
    ("Breathe", "Out and in again"),
    ("Gallop", "Two dips per cycle"),
    ("Chop", "Four gates per cycle"),
];

pub fn factory(i: usize) -> Shape {
    let s = Shape::new;
    match i {
        0 => s(&[
            (0.0, 0.0, 0.0),
            (0.05, 0.0, 0.18),
            (0.8, 1.0, 0.0),
            (1.0, 1.0, 0.0),
        ]),
        1 => s(&[
            (0.0, 0.0, 0.0),
            (0.12, 0.0, 0.1),
            (0.42, 1.0, 0.0),
            (1.0, 1.0, 0.0),
        ]),
        2 => s(&[
            (0.0, 0.0, 0.0),
            (0.04, 0.0, -0.2),
            (0.22, 1.0, 0.0),
            (1.0, 1.0, 0.0),
        ]),
        3 => s(&[
            (0.0, 0.0, 0.0),
            (0.08, 0.0, 0.35),
            (0.36, 0.5, -0.35),
            (0.75, 1.0, 0.0),
            (1.0, 1.0, 0.0),
        ]),
        4 => s(&[
            (0.0, 0.0, 0.0),
            (0.32, 0.0, 0.2),
            (0.85, 1.0, 0.0),
            (1.0, 1.0, 0.0),
        ]),
        5 => s(&[
            (0.0, 0.0, 0.0),
            (0.48, 0.0, 0.0),
            (0.52, 1.0, 0.0),
            (1.0, 1.0, 0.0),
        ]),
        6 => s(&[(0.0, 0.0, 0.5), (0.95, 1.0, 0.0), (1.0, 1.0, 0.0)]),
        7 => s(&[
            (0.0, 0.35, 0.0),
            (0.08, 0.35, 0.25),
            (0.4, 0.75, -0.25),
            (0.7, 1.0, 0.0),
            (1.0, 1.0, 0.0),
        ]),
        8 => s(&[
            (0.0, 0.0, 0.0),
            (0.18, 0.0, 0.4),
            (0.5, 0.5, -0.4),
            (0.85, 1.0, 0.0),
            (1.0, 1.0, 0.0),
        ]),
        9 => s(&[
            (0.0, 0.0, 0.0),
            (0.3, 0.0, 0.4),
            (0.65, 0.5, -0.4),
            (0.98, 1.0, 0.0),
            (1.0, 1.0, 0.0),
        ]),
        10 => s(&[
            (0.0, 1.0, 0.0),
            (0.2, 1.0, -0.15),
            (0.4, 0.0, 0.0),
            (1.0, 0.0, 0.0),
        ]),
        11 => s(&[
            (0.0, 1.0, 0.0),
            (0.45, 1.0, -0.15),
            (0.75, 0.0, 0.0),
            (1.0, 0.0, 0.0),
        ]),
        12 => s(&[(0.0, 1.0, 0.3), (0.95, 0.0, 0.0), (1.0, 0.0, 0.0)]),
        13 => s(&[(0.0, 1.0, 0.3), (0.5, 0.0, -0.3), (1.0, 1.0, 0.0)]),
        14 => s(&[
            (0.0, 0.0, 0.1),
            (0.45, 1.0, 0.0),
            (0.5, 0.2, 0.1),
            (0.75, 0.9, 0.0),
            (1.0, 1.0, 0.0),
        ]),
        _ => {
            let mut p = Vec::new();
            for k in 0..4 {
                let x = k as f32 * 0.25;
                p.push((x, 0.0, 0.0));
                p.push((x + 0.09, 0.0, 0.0));
                p.push((x + 0.12, 1.0, 0.0));
                p.push((if k == 3 { 1.0 } else { x + 0.235 }, 1.0, 0.0));
            }
            s(&p)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn factory_curves_are_valid_and_distinct() {
        let all: Vec<Shape> = (0..CURVE_COUNT).map(factory).collect();
        for (i, a) in all.iter().enumerate() {
            assert!(a.is_valid(), "{}", CURVES[i].0);
            assert!(all[..i].iter().all(|b| a != b), "{}", CURVES[i].0);
        }
    }

    #[test]
    fn table_follows_the_shape() {
        for i in 0..CURVE_COUNT {
            let shape = factory(i);
            let table = CurveTable::new(&shape);
            for k in 0..=1000 {
                let x = k as f32 / 1000.0;
                assert!(
                    (table.at(x) - shape.eval(x)).abs() < 0.02,
                    "curve {i} at {x}"
                );
            }
        }
    }

    #[test]
    fn editing_keeps_the_shape_valid() {
        let mut s = factory(0);
        let i = s.insert(0.5, 0.3).unwrap();
        s.move_node(i, -5.0, 9.0);
        assert!(s.is_valid());
        s.move_node(0, 0.7, 0.5);
        assert_eq!((s.0[0].x, s.0[0].y), (0.0, 0.5));
        assert!(!s.remove(0) && !s.remove(s.0.len() - 1) && s.remove(i));
        while s.insert(fast_x(s.0.len()), 0.5).is_some() {}
        assert!(s.is_valid() && s.0.len() <= MAX_NODES);
    }

    fn fast_x(n: usize) -> f32 {
        (n as f32 * 0.618_034).fract()
    }

    #[test]
    fn damaged_shapes_are_rejected() {
        assert!(!Shape(vec![]).is_valid());
        let mut s = factory(0);
        s.0[1].y = f32::NAN;
        assert!(!s.is_valid());
    }
}
