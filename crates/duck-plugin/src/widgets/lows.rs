//! The meter next to Phase: a dot on a line, to the right while the lows of your sound and the
//! kick add up, to the left while they cancel.

use duck_core::Scope;
use nih_plug_vizia::vizia::prelude::*;
use nih_plug_vizia::vizia::vg;
use std::sync::Arc;

use super::theme;

pub struct Lows(Arc<Scope>);

impl Lows {
    pub fn new(cx: &mut Context, scope: Arc<Scope>) -> Handle<'_, Self> {
        Self(scope).build(cx, |_| {})
    }

    /// The reading in words.
    pub fn text(value: Option<f32>) -> &'static str {
        match value {
            None => "No kick",
            Some(v) if v > 0.3 => "Adds up",
            Some(v) if v < -0.3 => "Cancels",
            Some(_) => "Neutral",
        }
    }
}

impl View for Lows {
    fn element(&self) -> Option<&'static str> {
        Some("duck-lows")
    }

    fn draw(&self, cx: &mut DrawContext, canvas: &mut Canvas) {
        let b = cx.bounds();
        if b.w == 0.0 || b.h == 0.0 {
            return;
        }
        let s = cx.scale_factor();
        let (r, y) = (4.0 * s, b.y + b.h / 2.0);
        let at = |v: f32| b.x + r + (v + 1.0) / 2.0 * (b.w - 2.0 * r);
        let line = |canvas: &mut Canvas, from: f32, to: f32, color| {
            let mut path = vg::Path::new();
            path.move_to(at(from), y);
            path.line_to(at(to), y);
            let mut paint = vg::Paint::color(theme::vg(color));
            paint.set_line_width(3.0 * s);
            paint.set_line_cap(vg::LineCap::Round);
            canvas.stroke_path(&path, &paint);
        };
        line(canvas, -1.0, 1.0, theme::TRACK);
        if let Some(v) = self.0.lows() {
            line(canvas, 0.0, v, theme::SOUND);
            let mut dot = vg::Path::new();
            dot.circle(at(v), y, r);
            canvas.fill_path(&dot, &vg::Paint::color(theme::vg(theme::TEXT)));
        }
    }
}
