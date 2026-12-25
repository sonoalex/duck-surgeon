//! The 16 curves of a plugin instance: the user's edits, saved in the project, and the tables
//! baked from them that the audio thread reads.

use duck_core::{factory, CurveTable, Shape, CURVE_COUNT};
use nih_plug::params::persist::PersistentField;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::RwLock;

pub struct CurveBank {
    shapes: RwLock<Vec<Shape>>,
    tables: Vec<CurveTable>,
    version: AtomicU32,
}

impl Default for CurveBank {
    fn default() -> Self {
        let shapes: Vec<Shape> = (0..CURVE_COUNT).map(factory).collect();
        Self {
            tables: shapes.iter().map(CurveTable::new).collect(),
            shapes: RwLock::new(shapes),
            version: AtomicU32::new(0),
        }
    }
}

impl CurveBank {
    /// Audio thread: no locks.
    pub fn table(&self, i: usize) -> &CurveTable {
        &self.tables[i.min(CURVE_COUNT - 1)]
    }

    pub fn shape(&self, i: usize) -> Shape {
        self.shapes.read().unwrap_or_else(|e| e.into_inner())[i].clone()
    }

    pub fn set_shape(&self, i: usize, shape: Shape) {
        debug_assert!(shape.is_valid());
        self.tables[i].bake(&shape);
        self.shapes.write().unwrap_or_else(|e| e.into_inner())[i] = shape;
        self.version.fetch_add(1, Ordering::Relaxed);
    }

    /// Changes with every edit and project load.
    pub fn version(&self) -> u32 {
        self.version.load(Ordering::Relaxed)
    }
}

impl<'a> PersistentField<'a, Vec<Shape>> for CurveBank {
    /// Loads saved curves; a missing or damaged one falls back to the factory's.
    fn set(&self, saved: Vec<Shape>) {
        let mut saved = saved.into_iter();
        for i in 0..CURVE_COUNT {
            let shape = saved.next().filter(Shape::is_valid);
            self.set_shape(i, shape.unwrap_or_else(|| factory(i)));
        }
    }

    fn map<F, R>(&self, f: F) -> R
    where
        F: Fn(&Vec<Shape>) -> R,
    {
        f(&self.shapes.read().unwrap_or_else(|e| e.into_inner()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edits_survive_a_save_and_reach_the_audio_thread() {
        let a = CurveBank::default();
        let mut shape = a.shape(4);
        shape.insert(0.1, 0.9).unwrap();
        a.set_shape(4, shape.clone());
        let json = a.map(|s| serde_json::to_string(s).unwrap());

        let b = CurveBank::default();
        b.set(serde_json::from_str(&json).unwrap());
        assert_eq!(b.shape(4), shape);
        assert!((b.table(4).at(0.1) - 0.9).abs() < 0.02);
    }

    #[test]
    fn damaged_projects_fall_back_to_the_factory() {
        let b = CurveBank::default();
        b.set(vec![Shape(vec![])]);
        assert_eq!(b.shape(0), factory(0));
    }
}
