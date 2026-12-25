//! The main display: the ducking curve over the kick and your sound, edited in place.
//!
//! Drag a point to move it, the line to bend it, or anywhere else to stretch the curve.
//! Double-click adds a point, or removes the one under the mouse.

use duck_core::{Range, Scope, Shape, BINS};
use nih_plug::prelude::Param;
use nih_plug_vizia::vizia::prelude::*;
use nih_plug_vizia::vizia::vg;
use std::sync::Arc;

use super::{theme, Placement};
use crate::editor::{set_param, UiEvent};
use crate::DuckParams;

/// How close the mouse has to be to grab something, in logical pixels.
const GRAB: f32 = 11.0;
const PAD: f32 = 24.0;

#[derive(Clone, Copy, PartialEq)]
enum Target {
    Node(usize),
    /// The segment that leaves this node.
    Line(usize),
    Body,
}

struct Drag {
    target: Target,
    start: (f32, f32),
    /// Bend or Stretch when the drag started.
    value: f32,
    before: Shape,
    moved: bool,
}

pub struct CurveView {
    params: Arc<DuckParams>,
    scope: Arc<Scope>,
    hover: Option<Target>,
    drag: Option<Drag>,
}

impl CurveView {
    pub fn new(cx: &mut Context, params: Arc<DuckParams>, scope: Arc<Scope>) -> Handle<'_, Self> {
        Self {
            params,
            scope,
            hover: None,
            drag: None,
        }
        .build(cx, |_| {})
    }

    fn shape(&self) -> Shape {
        self.params.curves.shape(self.params.curve_index())
    }

    /// What is under the mouse.
    fn target(&self, area: Area, mx: f32, my: f32) -> Target {
        let shape = self.shape();
        let place = Placement::of(&self.params);
        let near = shape
            .0
            .iter()
            .enumerate()
            .filter_map(|(i, n)| {
                let (x, y) = area.at(place.to_cycle(n.x), n.y)?;
                Some((i, (x - mx).hypot(y - my)))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((i, d)) = near {
            if d < GRAB * area.scale {
                return Target::Node(i);
            }
        }
        // Look a little to each side too: a steep line is far away vertically.
        let x = area.x_of(mx);
        let grab = GRAB * 0.7 * area.scale;
        for dx in [0.0, -grab / 2.0, grab / 2.0] {
            let x = (x + dx / area.w).clamp(0.0, 1.0);
            let y = area.y + (1.0 - place.gain(&shape, x)) * area.h;
            if (y - my).abs() < grab {
                return Target::Line(shape.segment(place.to_curve(x)));
            }
        }
        Target::Body
    }

    fn edit(&self, change: impl FnOnce(&mut Shape)) {
        let mut shape = self.shape();
        change(&mut shape);
        self.params
            .curves
            .set_shape(self.params.curve_index(), shape);
    }

    fn drag_to(&mut self, cx: &mut EventContext, area: Area, mx: f32, my: f32) {
        let Some(drag) = &mut self.drag else {
            return;
        };
        let (dx, dy) = (mx - drag.start.0, my - drag.start.1);
        if !drag.moved && dx.hypot(dy) < 2.0 * area.scale {
            return;
        }
        drag.moved = true;
        let (target, value) = (drag.target, drag.value);
        match target {
            Target::Node(i) => {
                let mut x = area.x_of(mx).clamp(0.0, 1.0);
                if cx.modifiers().contains(Modifiers::SHIFT) {
                    x = (x * 16.0).round() / 16.0;
                }
                let x = Placement::of(&self.params).to_curve(x);
                let y = area.y_of(my);
                self.edit(|s| s.move_node(i, x, y));
            }
            Target::Line(i) => self.edit(|s| {
                // Dragging up lifts the line, whichever way it runs.
                let way = if s.0[i + 1].y >= s.0[i].y { 1.0 } else { -1.0 };
                s.0[i].bend = (value + way * dy / area.h * 2.0).clamp(-1.0, 1.0);
            }),
            Target::Body => {
                let v = (value + dx / area.w * 2.0).clamp(-1.0, 1.0);
                let p = &self.params.stretch;
                cx.emit(
                    nih_plug_vizia::widgets::RawParamEvent::SetParameterNormalized(
                        p.as_ptr(),
                        p.preview_normalized(v),
                    ),
                );
            }
        }
        cx.needs_redraw();
    }

    fn release(&mut self, cx: &mut EventContext) {
        let Some(drag) = self.drag.take() else {
            return;
        };
        cx.release();
        if drag.target == Target::Body {
            cx.emit(nih_plug_vizia::widgets::RawParamEvent::EndSetParameter(
                self.params.stretch.as_ptr(),
            ));
        } else if drag.moved {
            self.commit(cx, drag.before);
        }
    }

    /// Ends an edit: remembers the curve before it for Undo, and tells the host.
    fn commit(&self, cx: &mut EventContext, before: Shape) {
        cx.emit(UiEvent::Edited(self.params.curve_index(), before));
        touch(cx, &self.params);
    }
}

/// Curves are not parameters, so the host does not see an edit. Setting a parameter to the
/// value it has marks the project as changed.
pub fn touch(cx: &mut EventContext, params: &DuckParams) {
    let p = &params.curve;
    set_param(cx, p.as_ptr(), p.unmodulated_normalized_value());
}

/// The plot inside the display's padding, in physical pixels.
#[derive(Clone, Copy)]
struct Area {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    scale: f32,
}

impl Area {
    fn new(b: BoundingBox, scale: f32) -> Self {
        let pad = PAD * scale;
        Self {
            x: b.x + pad,
            y: b.y + pad,
            w: (b.w - 2.0 * pad).max(1.0),
            h: (b.h - 2.0 * pad).max(1.0),
            scale,
        }
    }

    /// Pixel position, or `None` when it falls outside the cycle.
    fn at(&self, x: f32, y: f32) -> Option<(f32, f32)> {
        (0.0..=1.0)
            .contains(&x)
            .then_some((self.x + x * self.w, self.y + (1.0 - y) * self.h))
    }
    fn x_of(&self, px: f32) -> f32 {
        (px - self.x) / self.w
    }
    fn y_of(&self, py: f32) -> f32 {
        (1.0 - (py - self.y) / self.h).clamp(0.0, 1.0)
    }

    /// The outline of a level per bin, rising from the floor: the same scale as the curve.
    fn outline(&self, level: impl Fn(usize) -> f32) -> vg::Path {
        // The loudest nearby bin, then a short average: hides the single cycles of a bass note.
        const STEPS: usize = 512;
        const NEAR: usize = 14;
        const BLUR: usize = 9;
        let around = |i: usize, reach: usize| i.saturating_sub(reach)..(i + reach + 1).min(STEPS);
        let raw: Vec<f32> = (0..STEPS)
            .map(|i| {
                let bins = i * BINS / STEPS..(i + 1) * BINS / STEPS;
                bins.map(&level).fold(0.0, f32::max).min(1.0)
            })
            .collect();
        let held: Vec<f32> = (0..STEPS)
            .map(|i| raw[around(i, NEAR)].iter().copied().fold(0.0, f32::max))
            .collect();
        let mut path = vg::Path::new();
        for i in 0..STEPS {
            let near = &held[around(i, BLUR)];
            let shown = near.iter().sum::<f32>() / near.len() as f32;
            let x = self.x + i as f32 / (STEPS - 1) as f32 * self.w;
            let y = self.y + (1.0 - shown) * self.h;
            if i == 0 {
                path.move_to(x, y);
            } else {
                path.line_to(x, y);
            }
        }
        path
    }

    /// The waveform around the middle of the plot, with a point per logical pixel.
    fn wave(&self, range: impl Fn(usize) -> Range) -> vg::Path {
        let steps = ((self.w / self.scale) as usize).clamp(2, BINS);
        let points: Vec<Range> = (0..steps)
            .map(|i| {
                let bins = i * BINS / steps..(i + 1) * BINS / steps;
                bins.map(&range).fold(Range::default(), |a, b| Range {
                    lo: a.lo.min(b.lo),
                    hi: a.hi.max(b.hi),
                })
            })
            .collect();
        let at = |i: usize, v: f32| {
            (
                self.x + i as f32 / (steps - 1) as f32 * self.w,
                self.y + (1.0 - v.clamp(-1.0, 1.0)) * self.h / 2.0,
            )
        };
        let mut path = vg::Path::new();
        let (x, y) = at(0, 0.0);
        path.move_to(x, y);
        for (i, p) in points.iter().enumerate() {
            let (x, y) = at(i, p.hi);
            path.line_to(x, y);
        }
        for (i, p) in points.iter().enumerate().rev() {
            let (x, y) = at(i, p.lo);
            path.line_to(x, y);
        }
        path.close();
        path
    }

    fn close(&self, mut path: vg::Path) -> vg::Path {
        path.line_to(self.x + self.w, self.y + self.h);
        path.line_to(self.x, self.y + self.h);
        path.close();
        path
    }

    /// Fades from `top` to `bottom` alpha down the plot.
    fn fade(&self, color: theme::Rgb, top: u8, bottom: u8) -> vg::Paint {
        vg::Paint::linear_gradient(
            0.0,
            self.y,
            0.0,
            self.y + self.h,
            theme::vga(color, top),
            theme::vga(color, bottom),
        )
    }
}

impl View for CurveView {
    fn element(&self) -> Option<&'static str> {
        Some("duck-curve")
    }

    fn event(&mut self, cx: &mut EventContext, event: &mut Event) {
        event.map(|window_event, meta| {
            let area = Area::new(cx.bounds(), cx.scale_factor());
            let (mx, my) = (cx.mouse().cursorx, cx.mouse().cursory);
            match window_event {
                WindowEvent::MouseDown(MouseButton::Left)
                | WindowEvent::MouseTripleClick(MouseButton::Left) => {
                    let target = self.target(area, mx, my);
                    let before = self.shape();
                    let value = match target {
                        Target::Line(i) => before.0[i].bend,
                        _ => self.params.stretch.value(),
                    };
                    if target == Target::Body {
                        cx.emit(nih_plug_vizia::widgets::RawParamEvent::BeginSetParameter(
                            self.params.stretch.as_ptr(),
                        ));
                    }
                    self.drag = Some(Drag {
                        target,
                        start: (mx, my),
                        value,
                        before,
                        moved: false,
                    });
                    cx.capture();
                    meta.consume();
                }
                WindowEvent::MouseDoubleClick(MouseButton::Left) => {
                    self.release(cx);
                    let before = self.shape();
                    let mut changed = false;
                    match self.target(area, mx, my) {
                        Target::Node(i) => self.edit(|s| changed = s.remove(i)),
                        _ => {
                            let x = area.x_of(mx).clamp(0.0, 1.0);
                            let x = Placement::of(&self.params).to_curve(x);
                            self.edit(|s| changed = s.insert(x, area.y_of(my)).is_some());
                        }
                    }
                    if changed {
                        self.commit(cx, before);
                    }
                    cx.needs_redraw();
                    meta.consume();
                }
                WindowEvent::MouseMove(x, y) => {
                    if self.drag.is_some() {
                        self.drag_to(cx, area, *x, *y);
                    } else {
                        let hover = Some(self.target(area, *x, *y));
                        if hover != self.hover {
                            self.hover = hover;
                            cx.emit(WindowEvent::SetCursor(match hover {
                                Some(Target::Node(_)) => CursorIcon::Move,
                                Some(Target::Line(_)) => CursorIcon::NsResize,
                                _ => CursorIcon::EwResize,
                            }));
                            cx.needs_redraw();
                        }
                    }
                }
                WindowEvent::MouseLeave => {
                    if self.hover.take().is_some() {
                        cx.emit(WindowEvent::SetCursor(CursorIcon::Default));
                        cx.needs_redraw();
                    }
                }
                WindowEvent::MouseUp(MouseButton::Left) => self.release(cx),
                _ => {}
            }
        });
    }

    fn draw(&self, cx: &mut DrawContext, canvas: &mut Canvas) {
        let b = cx.bounds();
        if b.w == 0.0 || b.h == 0.0 {
            return;
        }
        let s = cx.scale_factor();
        let area = Area::new(b, s);

        let mut back = vg::Path::new();
        back.rect(b.x, b.y, b.w, b.h);
        canvas.fill_path(&back, &vg::Paint::color(theme::vg(theme::PANEL)));

        // Quarters of the cycle only, barely there.
        let mut grid = vg::Path::new();
        for i in 1..4 {
            let x = area.x + area.w * i as f32 / 4.0;
            grid.move_to(x, b.y);
            grid.line_to(x, b.y + b.h);
        }
        let mut line = vg::Paint::color(theme::vga(theme::TEXT, 14));
        line.set_line_width(s);
        canvas.stroke_path(&grid, &line);

        let peaks = |i: usize| self.scope.peaks(i);
        let has_kick = (0..BINS).any(|i| peaks(i).kick.peak() > 0.001);
        if self.params.shows_wave() {
            // Your sound before (dim) and after, and the kick.
            let solid = |color, alpha| vg::Paint::color(theme::vga(color, alpha));
            canvas.fill_path(&area.wave(|i| peaks(i).input), &solid(theme::SOUND, 38));
            canvas.fill_path(&area.wave(|i| peaks(i).output), &solid(theme::SOUND, 165));
            if has_kick {
                canvas.fill_path(&area.wave(|i| peaks(i).kick), &solid(theme::CORAL, 150));
            }
        } else {
            let mut thin = vg::Paint::color(theme::vga(theme::SOUND, 70));
            thin.set_line_width(1.2 * s);
            canvas.stroke_path(&area.outline(|i| peaks(i).input.peak()), &thin);
            let output = area.close(area.outline(|i| peaks(i).output.peak()));
            canvas.fill_path(&output, &area.fade(theme::SOUND, 130, 40));
            if has_kick {
                let kick = area.outline(|i| peaks(i).kick.peak());
                canvas.fill_path(&area.close(kick.clone()), &area.fade(theme::CORAL, 150, 45));
                let mut edge = vg::Paint::color(theme::vg(theme::CORAL));
                edge.set_line_width(1.6 * s);
                canvas.stroke_path(&kick, &edge);
            }
        }

        let shape = self.shape();
        let place = Placement::of(&self.params);
        let bypass = self.params.bypass.value();
        let color = if bypass {
            theme::TEXT_SOFT
        } else {
            theme::AMBER
        };
        let steps = (area.w / s / 4.0).max(32.0) as usize;
        let mut curve = vg::Path::new();
        for i in 0..=steps {
            let x = i as f32 / steps as f32;
            let (px, py) = (
                area.x + x * area.w,
                area.y + (1.0 - place.gain(&shape, x)) * area.h,
            );
            if i == 0 {
                curve.move_to(px, py);
            } else {
                curve.line_to(px, py);
            }
        }
        if !bypass {
            canvas.fill_path(&area.close(curve.clone()), &area.fade(color, 34, 0));
        }

        let active = self.drag.as_ref().map(|d| d.target).or(self.hover);
        let on_line = matches!(active, Some(Target::Line(_)));
        // A soft glow under a crisp line.
        let glow: &[(f32, u8)] = if bypass {
            &[(2.0, 255)]
        } else {
            &[(18.0, 7), (14.0, 8), (10.0, 10), (6.5, 16), (2.6, 255)]
        };
        for &(width, alpha) in glow {
            let mut stroke = vg::Paint::color(theme::vga(color, alpha));
            stroke.set_line_width((width + if on_line { 1.4 } else { 0.0 }) * s);
            stroke.set_line_join(vg::LineJoin::Round);
            stroke.set_line_cap(vg::LineCap::Round);
            canvas.stroke_path(&curve, &stroke);
        }

        // All the points in one go; the one being held on top.
        let (mut rims, mut dots) = (vg::Path::new(), vg::Path::new());
        let mut held = None;
        for (i, n) in shape.0.iter().enumerate() {
            let Some((x, y)) = area.at(place.to_cycle(n.x), n.y) else {
                continue;
            };
            if active == Some(Target::Node(i)) {
                held = Some((x, y));
            } else {
                rims.circle(x, y, 6.0 * s);
                dots.circle(x, y, 4.0 * s);
            }
        }
        canvas.fill_path(&rims, &vg::Paint::color(theme::vg(theme::PANEL)));
        canvas.fill_path(&dots, &vg::Paint::color(theme::vg(color)));
        if let Some((x, y)) = held {
            for (r, fill) in [
                (13.0, theme::vga(color, 60)),
                (7.0, theme::vg(theme::PANEL)),
                (5.0, theme::vg(theme::TEXT)),
            ] {
                let mut dot = vg::Path::new();
                dot.circle(x, y, r * s);
                canvas.fill_path(&dot, &vg::Paint::color(fill));
            }
        }

        if let Some(phase) = self.scope.phase() {
            let x = area.x + phase * area.w;
            let mut head = vg::Path::new();
            head.move_to(x, b.y);
            head.line_to(x, b.y + b.h);
            let mut paint = vg::Paint::color(theme::vga(theme::TEXT, 60));
            paint.set_line_width(1.2 * s);
            canvas.stroke_path(&head, &paint);
            let mut dot = vg::Path::new();
            dot.circle(
                x,
                area.y + (1.0 - place.gain(&shape, phase)) * area.h,
                4.0 * s,
            );
            canvas.fill_path(&dot, &vg::Paint::color(theme::vg(theme::TEXT)));
        }
    }
}
