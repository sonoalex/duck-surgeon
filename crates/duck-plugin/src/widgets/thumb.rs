//! A curve button: shows the curve as it will sound, with your edits, Stretch and Shift.

use nih_plug_vizia::vizia::prelude::*;
use nih_plug_vizia::vizia::vg;
use std::sync::Arc;

use super::{theme, Placement};
use crate::editor::UiEvent;
use crate::DuckParams;

pub struct Thumb {
    params: Arc<DuckParams>,
    index: usize,
    hovered: bool,
}

impl Thumb {
    pub fn new(cx: &mut Context, params: Arc<DuckParams>, index: usize) -> Handle<'_, Self> {
        Self {
            params,
            index,
            hovered: false,
        }
        .build(cx, |_| {})
    }
}

impl View for Thumb {
    fn element(&self) -> Option<&'static str> {
        Some("duck-thumb")
    }

    fn event(&mut self, cx: &mut EventContext, event: &mut Event) {
        event.map(|e, _| match e {
            WindowEvent::MouseEnter => {
                self.hovered = true;
                cx.emit(UiEvent::Peek(Some(self.index)));
                cx.needs_redraw();
            }
            WindowEvent::MouseLeave => {
                self.hovered = false;
                cx.emit(UiEvent::Peek(None));
                cx.needs_redraw();
            }
            _ => {}
        });
    }

    fn draw(&self, cx: &mut DrawContext, canvas: &mut Canvas) {
        let b = cx.bounds();
        if b.w == 0.0 || b.h == 0.0 {
            return;
        }
        let s = cx.scale_factor();
        let on = self.params.curve_index() == self.index;
        if on || self.hovered {
            let mut back = vg::Path::new();
            back.rounded_rect(b.x, b.y, b.w, b.h, 10.0 * s);
            let fill = if on {
                theme::vga(theme::AMBER, 30)
            } else {
                theme::vg(theme::RAISED)
            };
            canvas.fill_path(&back, &vg::Paint::color(fill));
        }

        let shape = self.params.curves.shape(self.index);
        let place = Placement::of(&self.params);
        let (px, py) = (10.0 * s, 13.0 * s);
        let (w, h) = (b.w - 2.0 * px, b.h - 2.0 * py);
        let mut line = vg::Path::new();
        for i in 0..=48 {
            let x = i as f32 / 48.0;
            let y = b.y + py + (1.0 - place.gain(&shape, x)) * h;
            if i == 0 {
                line.move_to(b.x + px, y);
            } else {
                line.line_to(b.x + px + x * w, y);
            }
        }
        let mut stroke = vg::Paint::color(theme::vg(match (on, self.hovered) {
            (true, _) => theme::AMBER,
            (_, true) => theme::TEXT,
            _ => theme::TEXT_SOFT,
        }));
        stroke.set_line_width(1.8 * s);
        stroke.set_line_join(vg::LineJoin::Round);
        stroke.set_line_cap(vg::LineCap::Round);
        canvas.stroke_path(&line, &stroke);
    }
}
