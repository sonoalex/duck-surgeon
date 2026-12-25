//! Built-in bass and kick for the demo window: four to the floor, synced to the transport.
//! Both sit on the same note and the bass restarts with the kick, as in a tuned track.

use nih_plug::prelude::*;

#[derive(Default)]
pub struct Demo {
    sample: u64,
    kick: Vec<f32>,
}

impl Demo {
    pub fn init(&mut self, config: &BufferConfig) {
        self.kick = vec![0.0; config.max_buffer_size as usize];
    }

    pub fn fill(&mut self, buffer: &mut Buffer, aux: &mut AuxiliaryBuffers, t: &Transport) {
        let sr = t.sample_rate as f64;
        let beat = sr * 60.0 / t.tempo.unwrap_or(120.0);
        let start = t.pos_samples().map_or(self.sample, |p| p.max(0) as u64);
        let tau = std::f64::consts::TAU;
        for (i, k) in self.kick[..buffer.samples()].iter_mut().enumerate() {
            let s = (((start + i as u64) as f64 % beat) / sr) as f32;
            let phase = 55.0 * s + 5.0 * (1.0 - (-s / 0.03).exp());
            *k = 0.9 * (std::f32::consts::TAU * phase).sin() * (-s / 0.09).exp();
        }
        for (i, frame) in buffer.iter_samples().enumerate() {
            let s = (start + i as u64) as f64 % beat / sr;
            let bass: f64 = (1..8)
                .map(|h| (tau * 55.0 * h as f64 * s).sin() / h as f64)
                .sum();
            for v in frame {
                *v = 0.4 * bass as f32;
            }
        }
        for input in aux.inputs.iter_mut() {
            for channel in input.as_slice() {
                channel.copy_from_slice(&self.kick[..channel.len()]);
            }
        }
        self.sample = start + buffer.samples() as u64;
    }
}
