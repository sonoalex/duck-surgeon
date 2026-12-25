# Patched vizia_baseview

A copy of `crates/vizia_baseview` from https://github.com/robbert-vdh/vizia (tag
`patched-2024-05-06`, commit `e3fab55`, MIT, see LICENSE).

Upstream works out whether the window needs a repaint and then repaints on every 15 ms tick
anyway, which keeps a plugin window busy even when the song is stopped. This copy skips the
ticks with nothing to draw. The changes are marked `PATCH`. `[patch]` in the workspace's
`Cargo.toml` puts it in place of the original.
