//! Duck Surgeon engine: a volume curve that restarts with the beat, a MIDI note or a kick.
//!
//! No allocation, locks or system calls after construction, and no latency in any mode.

pub mod curve;
pub mod detector;
pub mod engine;
pub mod fit;
pub mod phase;
pub mod scope;
pub mod split;

pub use curve::{factory, CurveTable, Node, Shape, CURVES, CURVE_COUNT};
pub use engine::{stretch_ratio, Engine, Settings, Transport, Trigger};
pub use scope::{Range, Scope, BINS};
