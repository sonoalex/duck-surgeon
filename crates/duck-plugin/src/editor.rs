//! Duck Surgeon editor (vizia): one page. The curve in the middle, Mix next to it, the 16
//! curves below, and everything else in three panels.

use duck_core::{factory, fit::stretch_for_kick, Scope, Shape, CURVES, CURVE_COUNT};
use nih_plug::prelude::*;
use nih_plug_vizia::vizia::prelude::*;
use nih_plug_vizia::widgets::{RawParamEvent, ResizeHandle};
use nih_plug_vizia::{assets, create_vizia_editor, ViziaState, ViziaTheming};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::params::{Length, TriggerMode};
use crate::widgets::curve_view::touch;
use crate::widgets::{theme, CurveView, Knob, Logo, Lows, Thumb};
use crate::DuckParams;

const POPPINS_REGULAR: &[u8] = include_bytes!("../assets/fonts/Poppins-Regular.ttf");
const POPPINS_MEDIUM: &[u8] = include_bytes!("../assets/fonts/Poppins-Medium.ttf");

/// Undo steps kept while the window is open.
const UNDO_STEPS: usize = 100;

const HINT: &str = "Drag points or the line, or drag anywhere to stretch. \
                    Double-click adds or removes a point.";

pub fn default_state() -> Arc<ViziaState> {
    ViziaState::new(|| (1100, 640))
}

/// Limits how often the playhead repaints the window. Every repaint draws all of it, so this is
/// most of what an open window costs. Edits and knobs still repaint at once.
#[derive(Default)]
struct Pace(Mutex<(Option<Instant>, u32)>);

impl Pace {
    /// Just under two ticks of the window's 15 ms timer: about 33 frames a second.
    const EVERY: Duration = Duration::from_millis(26);

    /// The scope's frame, held back until it is time for a new one.
    fn frame(&self, scope: &Scope) -> u32 {
        let mut last = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let new = scope.frame();
        if new != last.1 && last.0.is_none_or(|t| t.elapsed() >= Self::EVERY) {
            *last = (Some(Instant::now()), new);
        }
        last.1
    }
}

#[derive(Lens)]
struct UiData {
    pace: Pace,
    params: Arc<DuckParams>,
    scope: Arc<Scope>,
    undo: Vec<(usize, Shape)>,
    status: String,
    /// The curve button under the mouse.
    peek: Option<usize>,
}

pub enum UiEvent {
    /// A curve was edited; this is what it was before.
    Edited(usize, Shape),
    Undo,
    ResetCurve,
    Fit,
    ClearStatus,
    Peek(Option<usize>),
    /// Waveform (true) or levels in the display.
    ShowWave(bool),
}

/// Sets a parameter in one gesture, so hosts record it.
pub fn set_param(cx: &mut EventContext, param: ParamPtr, normalized: f32) {
    cx.emit(RawParamEvent::BeginSetParameter(param));
    cx.emit(RawParamEvent::SetParameterNormalized(param, normalized));
    cx.emit(RawParamEvent::EndSetParameter(param));
}

impl UiData {
    fn push_undo(&mut self, curve: usize, shape: Shape) {
        if self.undo.len() == UNDO_STEPS {
            self.undo.remove(0);
        }
        self.undo.push((curve, shape));
    }
}

impl Model for UiData {
    fn event(&mut self, cx: &mut EventContext, event: &mut Event) {
        let params = self.params.clone();
        event.map(|e, _| {
            match e {
                UiEvent::Edited(curve, before) => {
                    self.push_undo(*curve, before.clone());
                    self.status.clear();
                }
                UiEvent::Undo => {
                    if let Some((curve, shape)) = self.undo.pop() {
                        params.curves.set_shape(curve, shape);
                        let p = &params.curve;
                        set_param(cx, p.as_ptr(), p.preview_normalized(curve as i32 + 1));
                    }
                }
                UiEvent::ResetCurve => {
                    let i = params.curve_index();
                    let before = params.curves.shape(i);
                    if before != factory(i) {
                        self.push_undo(i, before);
                        params.curves.set_shape(i, factory(i));
                        touch(cx, &params);
                    }
                    for p in [&params.stretch, &params.shift] {
                        set_param(cx, p.as_ptr(), p.default_normalized_value());
                    }
                }
                UiEvent::Fit => {
                    let kick = self.scope.kick();
                    let table = params.curves.table(params.curve_index());
                    self.status = if kick.iter().all(|&v| v < 0.003) {
                        "Route your kick to the sidechain input and press play".into()
                    } else if let Some(v) = stretch_for_kick(&kick, table, params.shift.value()) {
                        let p = &params.stretch;
                        set_param(cx, p.as_ptr(), p.preview_normalized(v));
                        "Fitted to your kick".into()
                    } else {
                        "This curve does not come back up: nothing to fit".into()
                    };
                }
                UiEvent::ClearStatus => self.status.clear(),
                UiEvent::Peek(curve) => self.peek = *curve,
                UiEvent::ShowWave(on) => {
                    *params.show_wave.write().unwrap_or_else(|e| e.into_inner()) = *on;
                    touch(cx, &params);
                }
            };
        });
    }
}

pub fn create(params: Arc<DuckParams>, scope: Arc<Scope>) -> Option<Box<dyn Editor>> {
    let state = params.editor_state.clone();
    create_vizia_editor(state, ViziaTheming::Custom, move |cx, _| {
        assets::register_noto_sans_light(cx);
        assets::register_noto_sans_thin(cx);
        cx.add_font_mem(POPPINS_REGULAR);
        cx.add_font_mem(POPPINS_MEDIUM);
        if let Err(err) = cx.add_stylesheet(include_style!("src/editor.css")) {
            nih_error!("Failed to load stylesheet: {err:?}");
        }
        UiData {
            pace: Pace::default(),
            params: params.clone(),
            scope: scope.clone(),
            undo: Vec::new(),
            status: String::new(),
            peek: None,
        }
        .build(cx);

        let (params, scope) = (params.clone(), scope.clone());
        let meter = scope.clone();
        #[cfg(feature = "demo")]
        let demo_params = params.clone();
        VStack::new(cx, move |cx| {
            header(cx, &params);
            CurveView::new(cx, params.clone(), scope.clone())
                .bind(UiData::root.map(|d| d.pace.frame(&d.scope)), |mut h, _| {
                    h.needs_redraw()
                })
                .bind(UiData::params.map(|p| look(p)), |mut h, _| h.needs_redraw());
            caption(cx);
            curve_row(cx, &params);
            HStack::new(cx, |cx| {
                mix_section(cx);
                divider(cx);
                timing_section(cx, &params);
                divider(cx);
                shape_section(cx);
                divider(cx);
                phase_section(cx, &params, meter.clone());
                divider(cx);
                band_section(cx, &params);
            })
            .class("dock")
            .height(Pixels(164.0));
        })
        .class("root");

        ResizeHandle::new(cx);
        #[cfg(feature = "demo")]
        crate::widgets::snapshot::Snapshot::install(
            cx,
            &demo_params,
            UiData::scope.map(|s| s.frame()),
        );
    })
}

/// A button that sets a parameter to one value and lights up while it has it.
fn pick(cx: &mut Context, class: &str, text: &str, param: ParamPtr, value: f32) {
    let is_on = move |_: &Arc<DuckParams>| {
        // SAFETY: the pointer belongs to the parameters the editor keeps alive.
        (unsafe { param.unmodulated_normalized_value() } - value).abs() < 1e-3
    };
    Label::new(cx, text)
        .class(class)
        .toggle_class("on", UiData::params.map(is_on))
        .on_press(move |cx| set_param(cx, param, value));
}

fn segments<T: Enum + PartialEq + Copy + 'static>(cx: &mut Context, param: &EnumParam<T>) {
    let ptr = param.as_ptr();
    let last = (T::variants().len() - 1) as f32;
    HStack::new(cx, |cx| {
        for (i, name) in T::variants().iter().enumerate() {
            pick(cx, "pick", name, ptr, i as f32 / last);
        }
    })
    .class("segments");
}

fn toggle(cx: &mut Context, text: &str, param: &BoolParam) {
    let ptr = param.as_ptr();
    // SAFETY: as in `pick`.
    let is_on = move || unsafe { ptr.unmodulated_normalized_value() } > 0.5;
    Label::new(cx, text)
        .class("chip")
        .toggle_class("on", UiData::params.map(move |_| is_on()))
        .on_press(move |cx| set_param(cx, ptr, if is_on() { 0.0 } else { 1.0 }));
}

/// A knob with its value inside the ring.
fn dial<P: Param + 'static>(
    cx: &mut Context,
    size: f32,
    class: &str,
    get: impl Fn(&Arc<DuckParams>) -> &P + Copy + 'static,
) {
    ZStack::new(cx, |cx| {
        Knob::new(cx, UiData::params, get, theme::vg(theme::AMBER)).size(Pixels(size));
        Label::new(cx, UiData::params.map(move |p| get(p).to_string()))
            .class(class)
            .hoverable(false)
            .position_type(PositionType::SelfDirected)
            .space(Stretch(1.0));
    })
    .size(Pixels(size));
}

fn knob<P: Param + 'static>(
    cx: &mut Context,
    name: &str,
    get: impl Fn(&Arc<DuckParams>) -> &P + Copy + 'static,
) {
    VStack::new(cx, |cx| {
        dial(cx, 66.0, "value", get);
        Label::new(cx, name).class("meta");
    })
    .class("centered")
    .width(Pixels(72.0))
    // The label tucks into the gap of the ring.
    .row_between(Pixels(-4.0));
}

fn divider(cx: &mut Context) {
    Element::new(cx).class("divider");
}

fn header(cx: &mut Context, params: &DuckParams) {
    HStack::new(cx, |cx| {
        HStack::new(cx, |cx| {
            Logo::new(cx).size(Pixels(32.0));
            Label::new(cx, "Duck Surgeon").class("brand");
        })
        .col_between(Pixels(10.0))
        .child_top(Stretch(1.0))
        .child_bottom(Stretch(1.0));
        segments(cx, &params.trigger);
        HStack::new(cx, |cx| {
            Element::new(cx).width(Stretch(1.0));
            Label::new(cx, "Undo")
                .class("chip")
                .toggle_class("off", UiData::undo.map(|u| u.is_empty()))
                .on_press(|cx| cx.emit(UiEvent::Undo));
            Label::new(cx, "Reset curve")
                .class("chip")
                .on_press(|cx| cx.emit(UiEvent::ResetCurve));
            toggle(cx, "Bypass", &params.bypass);
        })
        .col_between(Pixels(8.0))
        .child_top(Stretch(1.0))
        .child_bottom(Stretch(1.0));
    })
    .class("header")
    .height(Pixels(60.0));
}

/// The line under the display: the curve's name, what just happened or how to edit, and Fit.
fn caption(cx: &mut Context) {
    HStack::new(cx, |cx| {
        let shown = |d: &UiData| d.peek.unwrap_or_else(|| d.params.curve_index());
        Label::new(cx, UiData::root.map(move |d| CURVES[shown(d)].0)).class("title");
        let note = UiData::root.map(move |d| match d.peek {
            Some(i) => CURVES[i].1.to_string(),
            None if d.status.is_empty() => HINT.to_string(),
            None => d.status.clone(),
        });
        Label::new(cx, note).class("meta");
        Element::new(cx).width(Stretch(1.0)).height(Pixels(1.0));
        HStack::new(cx, |cx| {
            for (name, wave) in [("Wave", true), ("Level", false)] {
                Label::new(cx, name)
                    .class("pick")
                    .toggle_class("on", UiData::params.map(move |p| p.shows_wave() == wave))
                    .on_press(move |cx| cx.emit(UiEvent::ShowWave(wave)));
            }
        })
        .class("segments");
        Label::new(cx, "Fit to kick")
            .class("chip")
            .class("fit")
            .on_press(|cx| cx.emit(UiEvent::Fit));
    })
    .class("caption")
    .height(Pixels(52.0))
    .col_between(Pixels(12.0));
}

/// Everything that changes how curves are drawn.
fn look(p: &DuckParams) -> (i32, u32, f32, f32, bool, (bool, bool)) {
    let set = p.settings();
    let wraps = set.trigger == duck_core::Trigger::Sync || set.repeat;
    (
        p.curve.value(),
        p.curves.version(),
        set.stretch,
        set.shift,
        wraps,
        (set.bypass, p.shows_wave()),
    )
}

fn mix_section(cx: &mut Context) {
    VStack::new(cx, |cx| {
        dial(cx, 112.0, "big-value", |p| &p.mix);
        Label::new(cx, "Mix").class("meta");
    })
    .class("centered")
    .width(Pixels(140.0))
    .row_between(Pixels(-14.0));
}

fn curve_row(cx: &mut Context, params: &Arc<DuckParams>) {
    HStack::new(cx, |cx| {
        for i in 0..CURVE_COUNT {
            let p = params.clone();
            Thumb::new(cx, params.clone(), i)
                .cursor(CursorIcon::Hand)
                .bind(UiData::params.map(|p| look(p)), |mut h, _| h.needs_redraw())
                .on_press(move |cx| {
                    let c = &p.curve;
                    cx.emit(UiEvent::ClearStatus);
                    set_param(cx, c.as_ptr(), c.preview_normalized(i as i32 + 1));
                });
        }
    })
    .class("curves")
    .height(Pixels(48.0))
    .col_between(Pixels(4.0));
}

fn timing_section(cx: &mut Context, params: &Arc<DuckParams>) {
    let params = params.clone();
    VStack::new(cx, move |cx| {
        Label::new(cx, "Length").class("meta");
        segments::<Length>(cx, &params.length);
        Binding::new(
            cx,
            UiData::params.map(|p| p.trigger.value().to_index()),
            move |cx, mode| {
                let mode = TriggerMode::from_index(mode.get(cx));
                HStack::new(cx, |cx| {
                    if mode == TriggerMode::Sync {
                        Label::new(cx, "Locked to your song. No kick needed.").class("meta");
                        return;
                    }
                    toggle(cx, "Loop", &params.repeat);
                    let (name, value) = match mode {
                        TriggerMode::Midi => ("Note", params.note.as_ptr()),
                        _ => ("Threshold", params.threshold.as_ptr()),
                    };
                    let amber = theme::vg(theme::AMBER);
                    if mode == TriggerMode::Midi {
                        Knob::new(cx, UiData::params, |p| &p.note, amber).size(Pixels(36.0));
                    } else {
                        Knob::new(cx, UiData::params, |p| &p.threshold, amber).size(Pixels(36.0));
                    }
                    Label::new(cx, name).class("meta");
                    // SAFETY: as in `pick`.
                    let text = move |_: &Arc<DuckParams>| unsafe {
                        value.normalized_value_to_string(value.unmodulated_normalized_value(), true)
                    };
                    Label::new(cx, UiData::params.map(text)).class("value");
                })
                .height(Pixels(36.0))
                .col_between(Pixels(10.0))
                .child_top(Stretch(1.0))
                .child_bottom(Stretch(1.0));
            },
        );
    })
    .child_left(Pixels(22.0))
    .child_top(Stretch(1.0))
    .child_bottom(Stretch(1.0))
    .row_between(Pixels(10.0));
}

fn shape_section(cx: &mut Context) {
    HStack::new(cx, |cx| {
        knob(cx, "Stretch", |p| &p.stretch);
        knob(cx, "Shift", |p| &p.shift);
        knob(cx, "Smooth", |p| &p.smooth);
    })
    .class("centered")
    .width(Pixels(236.0));
}

fn phase_section(cx: &mut Context, params: &DuckParams, scope: Arc<Scope>) {
    HStack::new(cx, |cx| {
        VStack::new(cx, |cx| {
            toggle(cx, "Invert", &params.invert);
            Lows::new(cx, scope)
                .size(Pixels(54.0))
                .height(Pixels(12.0))
                .bind(UiData::root.map(|d| d.pace.frame(&d.scope)), |mut h, _| {
                    h.needs_redraw()
                });
            Label::new(cx, UiData::scope.map(|s| Lows::text(s.lows()))).class("meta");
        })
        .width(Pixels(56.0))
        .child_top(Stretch(1.0))
        .child_bottom(Stretch(1.0))
        .row_between(Pixels(6.0));
        knob(cx, "Phase", |p| &p.phase);
    })
    .class("centered")
    .width(Pixels(162.0))
    .col_between(Pixels(8.0));
}

fn band_section(cx: &mut Context, params: &DuckParams) {
    HStack::new(cx, |cx| {
        VStack::new(cx, |cx| {
            toggle(cx, "Lows only", &params.band);
            toggle(cx, "Listen", &params.band_solo);
        })
        .width(Auto)
        .child_top(Stretch(1.0))
        .child_bottom(Stretch(1.0))
        .row_between(Pixels(8.0));
        knob(cx, "Below", |p| &p.band_hz);
    })
    .class("centered")
    .width(Pixels(194.0))
    .col_between(Pixels(10.0));
}
