//! Duck Surgeon plugin: wraps `duck-core` as a CLAP and VST3 effect with a sidechain input.

// Triggered inside nih-plug's `nih_export_vst3!` expansion (vst3-com vtables), not our code.
#![allow(semicolon_in_expressions_from_non_local_macros)]

use duck_core::{Engine, Scope, Transport, Trigger};
use nih_plug::prelude::*;
use std::num::NonZeroU32;
use std::sync::Arc;

mod compat;
mod curves;
#[cfg(feature = "demo")]
mod demo;
mod editor;
mod params;
mod widgets;

pub use params::DuckParams;

pub struct DuckSurgeon {
    params: Arc<DuckParams>,
    scope: Arc<Scope>,
    engine: Engine,
    /// The second channel of a mono track: the engine always runs in stereo.
    spare: Vec<f32>,
    last_trigger: Trigger,
    last_beats: f64,
    #[cfg(feature = "demo")]
    demo: demo::Demo,
}

impl Default for DuckSurgeon {
    fn default() -> Self {
        Self {
            params: Arc::default(),
            scope: Arc::default(),
            engine: Engine::new(44_100.0),
            spare: Vec::new(),
            last_trigger: Trigger::Sync,
            last_beats: 1.0,
            #[cfg(feature = "demo")]
            demo: demo::Demo::default(),
        }
    }
}

const STEREO: NonZeroU32 = NonZeroU32::new(2).unwrap();
const MONO: NonZeroU32 = NonZeroU32::new(1).unwrap();

const fn layout(channels: NonZeroU32, sidechain: &'static [NonZeroU32]) -> AudioIOLayout {
    AudioIOLayout {
        main_input_channels: Some(channels),
        main_output_channels: Some(channels),
        aux_input_ports: sidechain,
        aux_output_ports: &[],
        names: PortNames {
            layout: None,
            main_input: None,
            main_output: None,
            aux_inputs: &["Kick"],
            aux_outputs: &[],
        },
    }
}

impl Plugin for DuckSurgeon {
    const NAME: &'static str = "Duck Surgeon";
    const VENDOR: &'static str = "Duck Surgeon";
    const URL: &'static str = "";
    const EMAIL: &'static str = "";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[
        layout(STEREO, &[STEREO]),
        layout(MONO, &[MONO]),
        layout(MONO, &[STEREO]),
    ];

    const MIDI_INPUT: MidiConfig = MidiConfig::Basic;

    type SysExMessage = ();
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn editor(&mut self, _async_executor: AsyncExecutor<Self>) -> Option<Box<dyn Editor>> {
        editor::create(self.params.clone(), self.scope.clone())
    }

    fn initialize(
        &mut self,
        _audio_io_layout: &AudioIOLayout,
        buffer_config: &BufferConfig,
        _context: &mut impl InitContext<Self>,
    ) -> bool {
        // Zero latency in every mode, so there is nothing to report to the host.
        self.engine = Engine::new(buffer_config.sample_rate);
        self.spare = vec![0.0; buffer_config.max_buffer_size as usize];
        #[cfg(feature = "demo")]
        self.demo.init(buffer_config);
        true
    }

    fn reset(&mut self) {
        self.engine.reset();
    }

    fn process(
        &mut self,
        buffer: &mut Buffer,
        aux: &mut AuxiliaryBuffers,
        context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        #[cfg(feature = "demo")]
        self.demo.fill(buffer, aux, context.transport());

        let set = self.params.settings();
        if set.trigger != self.last_trigger {
            self.last_trigger = set.trigger;
            self.engine.forget_trigger();
        }
        if set.beats != self.last_beats {
            self.last_beats = set.beats;
            self.scope.request_clear();
        }
        let table = self.params.curves.table(self.params.curve_index());
        // The display costs nothing while the window is closed.
        let scope = self
            .params
            .editor_state
            .is_open()
            .then_some(self.scope.as_ref());

        let samples = buffer.samples();
        let kick = aux.inputs.first_mut().map(|b| &*b.as_slice());
        let kick = kick.and_then(|k| match k {
            [l, r] => Some((&**l, &**r)),
            [m] => Some((&**m, &**m)),
            _ => None,
        });
        let (left, right): (&mut [f32], &mut [f32]) = match buffer.as_slice() {
            [l, r] => (l, r),
            [m] => {
                let spare = &mut self.spare[..samples];
                spare.copy_from_slice(m);
                (m, spare)
            }
            _ => return ProcessStatus::Normal,
        };

        let host = context.transport();
        let mut transport = Transport {
            playing: host.playing,
            bpm: host.tempo.unwrap_or(120.0),
            beat: host.pos_beats(),
        };
        let beats_per_sample = transport.bpm / 60.0 / host.sample_rate as f64;

        let note = self.params.note.value() - 1;
        let mut at = 0;
        while at < samples {
            // Up to the next note that triggers, sample-accurate.
            let mut end = samples;
            let mut hit = false;
            while let Some(event) = context.next_event() {
                let wanted = matches!(event, NoteEvent::NoteOn { note: n, .. }
                    if note < 0 || n as i32 == note);
                if wanted && set.trigger == Trigger::Midi {
                    end = (event.timing() as usize).clamp(at, samples);
                    hit = true;
                    break;
                }
            }
            if end > at {
                self.engine.process(
                    &mut left[at..end],
                    &mut right[at..end],
                    kick.map(|(l, r)| (&l[at..end], &r[at..end])),
                    &set,
                    transport,
                    table,
                    scope,
                );
                if let Some(beat) = &mut transport.beat {
                    *beat += (end - at) as f64 * beats_per_sample;
                }
            }
            if hit {
                self.engine.trigger();
            }
            at = end;
        }
        ProcessStatus::Normal
    }
}

impl ClapPlugin for DuckSurgeon {
    const CLAP_ID: &'static str = "dev.kicksurgeon.ducksurgeon";
    const CLAP_DESCRIPTION: Option<&'static str> = Some("Open-source sidechain ducking");
    const CLAP_MANUAL_URL: Option<&'static str> = None;
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[
        ClapFeature::AudioEffect,
        ClapFeature::Stereo,
        ClapFeature::Mono,
        ClapFeature::Compressor,
    ];
}

impl Vst3Plugin for DuckSurgeon {
    const VST3_CLASS_ID: [u8; 16] = *b"DuckSurgeonDuck1";
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] =
        &[Vst3SubCategory::Fx, Vst3SubCategory::Dynamics];
}

nih_export_clap!(DuckSurgeon);
nih_export_vst3!(DuckSurgeon);
