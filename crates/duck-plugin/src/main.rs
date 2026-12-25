//! Demo window: the plugin with a built-in bass and kick, no DAW needed.
//! `cargo run --release -p duck_plugin --features demo -- --backend dummy` runs it silently.

fn main() {
    nih_plug::prelude::nih_export_standalone::<duck_plugin::DuckSurgeon>();
}
