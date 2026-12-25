//! Demo builds only: saves the window as a BMP, for the docs and to check the UI.
//!
//! `DUCK_SNAPSHOT=file.bmp` is where it goes, and `DUCK_SET="trigger=1 mix=0.5"` sets
//! parameters (normalized values) first. `DUCK_INPUT="300,200 down 400,150 up"` then plays the
//! mouse, in window points. The app prints the curve and quits when the file is written.

use nih_plug::prelude::{ParamPtr, Params};
use nih_plug_vizia::vizia::prelude::*;
use nih_plug_vizia::vizia::vg;
use std::cell::Cell;
use std::sync::Arc;

use crate::editor::set_param;
use crate::DuckParams;

/// Frames to wait, so the display has filled up.
const FRAMES: u32 = 120;

pub struct Snapshot {
    path: String,
    set: Cell<Vec<(ParamPtr, f32)>>,
    input: Vec<String>,
    params: Arc<DuckParams>,
    ticks: usize,
    frame: Cell<u32>,
}

impl Snapshot {
    /// Goes last in the tree, so everything else has been drawn.
    pub fn install(cx: &mut Context, params: &Arc<DuckParams>, frame: impl Lens<Target = u32>) {
        let Ok(path) = std::env::var("DUCK_SNAPSHOT") else {
            return;
        };
        let wanted = std::env::var("DUCK_SET").unwrap_or_default();
        let set = params
            .param_map()
            .into_iter()
            .filter_map(|(id, ptr, _)| {
                wanted.split_whitespace().find_map(|w| {
                    let (name, value) = w.split_once('=')?;
                    (name == id).then_some((ptr, value.parse().ok()?))
                })
            })
            .collect();
        Self {
            path,
            set: Cell::new(set),
            input: std::env::var("DUCK_INPUT")
                .unwrap_or_default()
                .split_whitespace()
                .map(String::from)
                .collect(),
            params: params.clone(),
            ticks: 0,
            frame: Cell::new(0),
        }
        .build(cx, |_| {})
        .position_type(PositionType::SelfDirected)
        .size(Pixels(1.0))
        .bind(frame, |mut h, _| {
            h.needs_redraw();
            h.context().emit(Apply);
        });
    }
}

struct Apply;

impl View for Snapshot {
    fn event(&mut self, cx: &mut EventContext, event: &mut Event) {
        event.map(|_: &Apply, _| {
            for (ptr, value) in self.set.take() {
                set_param(cx, ptr, value);
            }
            // Let the window settle, then one step every other frame.
            self.ticks += 1;
            if self.ticks < 40 || self.ticks % 2 == 1 {
                return;
            }
            let Some(step) = self.input.get((self.ticks - 40) / 2) else {
                return;
            };
            let input = match step.as_str() {
                "down" => WindowEvent::MouseDown(MouseButton::Left),
                "up" => WindowEvent::MouseUp(MouseButton::Left),
                at => {
                    let (x, y) = at.split_once(',').expect("x,y");
                    let px = |v: &str| v.parse::<f32>().expect("a number") * cx.scale_factor();
                    WindowEvent::MouseMove(px(x), px(y))
                }
            };
            // The way the window itself reports the mouse.
            cx.emit_custom(
                Event::new(input)
                    .target(Entity::root())
                    .origin(Entity::root())
                    .propagate(Propagation::Up),
            );
        });
    }

    fn draw(&self, _: &mut DrawContext, canvas: &mut Canvas) {
        self.frame.set(self.frame.get() + 1);
        if self.frame.get() != FRAMES {
            return;
        }
        let image = canvas.screenshot().expect("reads the window back");
        std::fs::write(&self.path, bmp(&image)).expect("writes the snapshot");
        let p = &self.params;
        println!("curve {} stretch {} mix {}", p.curve, p.stretch, p.mix);
        for n in p.curves.shape(p.curve_index()).0 {
            println!("  {:.3} {:.3} bend {:.2}", n.x, n.y, n.bend);
        }
        std::process::exit(0);
    }
}

fn bmp(image: &vg::imgref::ImgVec<vg::rgb::RGBA8>) -> Vec<u8> {
    let (w, h) = (image.width() as u32, image.height() as u32);
    let mut out = b"BM".to_vec();
    for v in [
        54 + w * h * 4,
        0,
        54,
        40,
        w,
        h,
        1 | 32 << 16,
        0,
        w * h * 4,
        2835,
        2835,
        0,
        0,
    ] {
        out.extend(v.to_le_bytes());
    }
    let rows: Vec<_> = image.rows().collect();
    for p in rows.iter().rev().flat_map(|r| r.iter()) {
        out.extend([p.b, p.g, p.r, 255]);
    }
    out
}
