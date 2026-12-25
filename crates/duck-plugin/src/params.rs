//! Parameters. IDs, types and enum orders must never change once released: see `compat`.

use crate::curves::CurveBank;
use duck_core::{Settings, Trigger, CURVES, CURVE_COUNT};
use nih_plug::prelude::*;
use nih_plug_vizia::ViziaState;
use std::sync::{Arc, RwLock};

#[derive(Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum TriggerMode {
    #[id = "sync"]
    Sync,
    #[id = "midi"]
    #[name = "MIDI"]
    Midi,
    #[id = "audio"]
    Audio,
}

#[derive(Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Length {
    #[id = "16"]
    #[name = "1/16"]
    Sixteenth,
    #[id = "8t"]
    #[name = "1/8T"]
    EighthTriplet,
    #[id = "8"]
    #[name = "1/8"]
    Eighth,
    #[id = "4t"]
    #[name = "1/4T"]
    QuarterTriplet,
    #[id = "4"]
    #[name = "1/4"]
    Quarter,
    #[id = "4d"]
    #[name = "1/4D"]
    QuarterDotted,
    #[id = "2"]
    #[name = "1/2"]
    Half,
    #[id = "1"]
    #[name = "1/1"]
    Whole,
}

impl Length {
    pub fn beats(self) -> f64 {
        match self {
            Length::Sixteenth => 0.25,
            Length::EighthTriplet => 1.0 / 3.0,
            Length::Eighth => 0.5,
            Length::QuarterTriplet => 2.0 / 3.0,
            Length::Quarter => 1.0,
            Length::QuarterDotted => 1.5,
            Length::Half => 2.0,
            Length::Whole => 4.0,
        }
    }
}

#[derive(Params)]
pub struct DuckParams {
    #[persist = "editor"]
    pub editor_state: Arc<ViziaState>,
    #[persist = "curves"]
    pub curves: CurveBank,

    /// The display shows the waveform; otherwise smoothed levels.
    #[persist = "show_wave"]
    pub show_wave: RwLock<bool>,

    #[id = "bypass"]
    pub bypass: BoolParam,
    #[id = "mix"]
    pub mix: FloatParam,
    /// 1-based, as shown.
    #[id = "curve"]
    pub curve: IntParam,
    #[id = "trigger"]
    pub trigger: EnumParam<TriggerMode>,
    #[id = "length"]
    pub length: EnumParam<Length>,
    #[id = "loop"]
    pub repeat: BoolParam,
    #[id = "stretch"]
    pub stretch: FloatParam,
    #[id = "shift"]
    pub shift: FloatParam,
    #[id = "smooth"]
    pub smooth: FloatParam,
    #[id = "band"]
    pub band: BoolParam,
    #[id = "band_hz"]
    pub band_hz: FloatParam,
    #[id = "band_solo"]
    pub band_solo: BoolParam,
    #[id = "threshold"]
    pub threshold: FloatParam,
    /// 0: any note. Otherwise the MIDI note + 1.
    #[id = "note"]
    pub note: IntParam,
    #[id = "phase"]
    pub phase: FloatParam,
    #[id = "invert"]
    pub invert: BoolParam,
}

/// A -1..1 or 0..1 parameter shown in percent.
fn percent(name: &str, default: f32, min: f32, max: f32) -> FloatParam {
    FloatParam::new(name, default, FloatRange::Linear { min, max })
        .with_unit("%")
        .with_value_to_string(formatters::v2s_f32_percentage(0))
        .with_string_to_value(formatters::s2v_f32_percentage())
}

impl Default for DuckParams {
    fn default() -> Self {
        Self {
            editor_state: crate::editor::default_state(),
            curves: CurveBank::default(),
            show_wave: RwLock::new(true),
            bypass: BoolParam::new("Bypass", false).make_bypass(),
            mix: percent("Mix", 1.0, 0.0, 1.0),
            curve: IntParam::new(
                "Curve",
                1,
                IntRange::Linear {
                    min: 1,
                    max: CURVE_COUNT as i32,
                },
            )
            .with_value_to_string(Arc::new(|v| {
                format!("{v} {}", CURVES[(v - 1).clamp(0, 15) as usize].0)
            }))
            .with_string_to_value(Arc::new(|s| s.split_whitespace().next()?.parse().ok())),
            trigger: EnumParam::new("Trigger", TriggerMode::Sync),
            length: EnumParam::new("Length", Length::Quarter),
            repeat: BoolParam::new("Loop", false),
            stretch: percent("Stretch", 0.0, -1.0, 1.0),
            shift: percent("Shift", 0.0, -0.5, 0.5),
            smooth: FloatParam::new(
                "Smooth",
                2.0,
                FloatRange::Skewed {
                    min: 0.2,
                    max: 30.0,
                    factor: FloatRange::skew_factor(-1.5),
                },
            )
            .with_unit(" ms")
            .with_step_size(0.1),
            band: BoolParam::new("Band Split", false),
            band_hz: FloatParam::new(
                "Band Frequency",
                150.0,
                FloatRange::Skewed {
                    min: 20.0,
                    max: 5000.0,
                    factor: FloatRange::skew_factor(-2.2),
                },
            )
            .with_unit(" Hz")
            .with_value_to_string(formatters::v2s_f32_rounded(0)),
            band_solo: BoolParam::new("Band Listen", false),
            threshold: FloatParam::new(
                "Threshold",
                -30.0,
                FloatRange::Linear {
                    min: -60.0,
                    max: 0.0,
                },
            )
            .with_unit(" dB")
            .with_step_size(0.5),
            note: IntParam::new("Trigger Note", 0, IntRange::Linear { min: 0, max: 128 })
                .with_value_to_string(Arc::new(|v| match v {
                    0 => "Any".into(),
                    v => formatters::v2s_i32_note_formatter()(v - 1),
                }))
                .with_string_to_value(Arc::new(|s| {
                    if s.trim().eq_ignore_ascii_case("any") {
                        return Some(0);
                    }
                    Some(formatters::s2v_i32_note_formatter()(s)? + 1)
                })),
            phase: FloatParam::new(
                "Phase",
                0.0,
                FloatRange::Linear {
                    min: 0.0,
                    max: 180.0,
                },
            )
            .with_unit("°")
            .with_step_size(1.0),
            invert: BoolParam::new("Invert", false),
        }
    }
}

impl DuckParams {
    pub fn shows_wave(&self) -> bool {
        *self.show_wave.read().unwrap_or_else(|e| e.into_inner())
    }

    pub fn curve_index(&self) -> usize {
        (self.curve.value() - 1).clamp(0, CURVE_COUNT as i32 - 1) as usize
    }

    pub fn settings(&self) -> Settings {
        Settings {
            trigger: match self.trigger.value() {
                TriggerMode::Sync => Trigger::Sync,
                TriggerMode::Midi => Trigger::Midi,
                TriggerMode::Audio => Trigger::Audio,
            },
            beats: self.length.value().beats(),
            repeat: self.repeat.value(),
            mix: self.mix.value(),
            stretch: self.stretch.value(),
            shift: self.shift.value(),
            smooth_ms: self.smooth.value(),
            split_hz: self.band.value().then(|| self.band_hz.value()),
            solo: self.band_solo.value(),
            phase: self.phase.value(),
            invert: self.invert.value(),
            threshold: util::db_to_gain_fast(self.threshold.value()),
            bypass: self.bypass.value(),
        }
    }
}
