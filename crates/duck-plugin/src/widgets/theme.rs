//! Colours. Amber is what you control, coral is the kick, pale blue is your sound.
//! Keep in sync with `editor.css`.

use nih_plug_vizia::vizia::vg;

pub type Rgb = (u8, u8, u8);

/// The display.
pub const PANEL: Rgb = (0x12, 0x14, 0x18);
/// Buttons under the mouse.
pub const RAISED: Rgb = (0x1e, 0x21, 0x28);
/// Knob tracks.
pub const TRACK: Rgb = (0x2b, 0x2f, 0x38);
pub const TEXT: Rgb = (0xf3, 0xf4, 0xf6);
pub const TEXT_SOFT: Rgb = (0x8d, 0x94, 0xa1);

pub const AMBER: Rgb = (0xff, 0xc2, 0x3d);
pub const CORAL: Rgb = (0xff, 0x5f, 0x4a);
pub const SOUND: Rgb = (0x9f, 0xb6, 0xdd);

pub fn vg((r, g, b): Rgb) -> vg::Color {
    vg::Color::rgb(r, g, b)
}

pub fn vga((r, g, b): Rgb, alpha: u8) -> vg::Color {
    vg::Color::rgba(r, g, b, alpha)
}
