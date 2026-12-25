//! The logo: a coral kick over an amber curve that ducks out of its way.

use nih_plug_vizia::vizia::prelude::*;
use nih_plug_vizia::vizia::vg;

use super::theme;

pub struct Logo;

impl Logo {
    pub fn new(cx: &mut Context) -> Handle<'_, Self> {
        Self.build(cx, |_| {})
    }
}

impl View for Logo {
    fn element(&self) -> Option<&'static str> {
        Some("duck-logo")
    }

    fn draw(&self, cx: &mut DrawContext, canvas: &mut Canvas) {
        let b = cx.bounds();
        if b.w == 0.0 || b.h == 0.0 {
            return;
        }
        // Drawn on a 32x32 grid.
        let u = b.w.min(b.h) / 32.0;
        let p = |x: f32, y: f32| (b.x + x * u, b.y + y * u);

        let mut disc = vg::Path::new();
        let (x, y) = p(16.0, 16.0);
        disc.circle(x, y, 15.0 * u);
        canvas.fill_path(&disc, &vg::Paint::color(theme::vg(theme::RAISED)));

        let mut kick = vg::Path::new();
        for (x, h) in [(8.0, 14.0), (12.0, 9.0), (16.0, 4.0)] {
            let (x0, y0) = p(x, 16.0 - h / 2.0);
            kick.rounded_rect(x0 - 1.1 * u, y0, 2.2 * u, h * u, 1.1 * u);
        }
        canvas.fill_path(&kick, &vg::Paint::color(theme::vg(theme::CORAL)));

        let mut curve = vg::Path::new();
        let (x, y) = p(8.0, 25.0);
        curve.move_to(x, y);
        let ((ax, ay), (bx, by), (x, y)) = (p(19.0, 25.0), p(16.0, 9.0), p(25.5, 9.0));
        curve.bezier_to(ax, ay, bx, by, x, y);
        let mut stroke = vg::Paint::color(theme::vg(theme::AMBER));
        stroke.set_line_width(2.4 * u);
        stroke.set_line_cap(vg::LineCap::Round);
        canvas.stroke_path(&curve, &stroke);
    }
}
