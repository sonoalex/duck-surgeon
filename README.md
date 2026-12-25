<div align="center">

<img src="docs/img/logo.svg" width="104" alt="Duck Surgeon logo">

# Duck Surgeon

**Sidechain ducking with no latency.**
Put it on your bass and it gets out of the way of the kick.

[![CI](https://github.com/sonoalex/duck-surgeon/actions/workflows/ci.yml/badge.svg)](https://github.com/sonoalex/duck-surgeon/actions/workflows/ci.yml)
![Version](https://img.shields.io/badge/version-0.1.0--beta.1-ffc23d)
[![License: GPL-3.0](https://img.shields.io/badge/license-GPL--3.0-9fb6dd)](LICENSE)
![Formats](https://img.shields.io/badge/formats-VST3%20%C2%B7%20CLAP-ff5f4a)
![Platform](https://img.shields.io/badge/platform-macOS%20%C2%B7%20Windows-2b2f38)

[**Install**](#install) · [**Quick start**](#quick-start) · [**Controls**](#controls) ·
[**Known issues**](#known-issues) · [**Report a bug**](https://github.com/sonoalex/duck-surgeon/issues)

<img src="docs/img/duck-surgeon.png" width="900" alt="Duck Surgeon's window: the amber ducking curve over the kick in coral and the bass in blue, with 16 curves and the controls below">

</div>

You see the kick (coral), your sound before and after the ducking (dim and bright blue), and
the curve that shapes it (amber), all in one display.

- **No latency** in any mode, so nothing in your project shifts.
- **Three ways to trigger it:** the beat, a MIDI note, or the kick in the sidechain.
- **16 curves, all editable:** move, bend, add and remove points.
- **Fit to kick** matches the ducking to the length of your kick in one click.
- **Lows only** ducks the low end and leaves the rest of the sound alone.
- **Phase and Invert** line your bass up with the kick, and a meter tells whether the lows add
  up or cancel.
- **Light:** under 0.1% of one core for the sound ([figures](#next-to-kickstart-2)).

The sibling of [Kick Surgeon](https://github.com/sonoalex/kick-surgeon), which makes the kicks.

## Screenshots

<table>
<tr>
<td width="50%"><img src="docs/img/fit.png" alt="The curve stretched to the length of the kick, after pressing Fit to kick"><br><b>Fit to kick.</b> One click, and the bass comes back as the kick fades.</td>
<td width="50%"><img src="docs/img/edit.png" alt="A point of the curve being dragged in the display"><br><b>Edit the curve.</b> Drag points or bend the line right on the waveform.</td>
</tr>
<tr>
<td><img src="docs/img/audio.png" alt="Audio mode, with the Loop button and the Threshold knob"><br><b>Audio trigger.</b> Follows every kick in the sidechain, on the beat or not.</td>
<td><img src="docs/img/lows.png" alt="Level view with Lows only turned on"><br><b>Lows only, in Level view.</b> Smoothed levels, with only the low end ducked.</td>
</tr>
<tr>
<td colspan="2"><img src="docs/img/phase.png" alt="The Phase knob turned, with the meter next to it"><br><b>Phase.</b> The bass (bright) turned against the original (dim), and the meter that compares it with the kick.</td>
</tr>
</table>

## Install

> [!NOTE]
> The first beta is not published yet. When it is, the files will be on the
> [Releases page](https://github.com/sonoalex/duck-surgeon/releases). Until then, [build it](#build-from-source).

- **macOS 11 or later** (Apple Silicon and Intel): open the **.dmg** and double-click
  **Install.command**. macOS blocks it the first time. On macOS 15 or later, allow it in *System
  Settings → Privacy & Security → Open Anyway*; before that, right-click it and choose **Open**.
- **Windows 10 or later**, 64-bit: run the **Setup.exe**. If SmartScreen warns, *More info* →
  *Run anyway*.

The beta is not notarised by Apple and not signed on Windows, which is why both ask first. Then
rescan plug-ins in your DAW.

## Quick start

1. Put it on the bass. It ducks on every beat right away (**Sync**).
2. Pick one of the 16 curves and set **Mix**.
3. Send your kick to the plugin's sidechain input to see it in coral, and press **Fit to
   kick**: the curve stretches to the length of your kick.

## Controls

| Control | What it does |
|---|---|
| **Sync / MIDI / Audio** | The curve restarts with the beat, with a note, or with each kick in the sidechain |
| **Length** | 1/16 to 1/1, with triplets and dotted. 1/1 is four beats |
| **Loop** | MIDI and Audio: repeat until the next trigger instead of playing once |
| **Note / Threshold** | Which note triggers / how loud a kick has to be |
| **Stretch** | Longer or shorter ducking |
| **Shift** | Earlier or later |
| **Smooth** | Rounds off jumps, so nothing clicks. Raise it if a pure sub still does |
| **Lows only** | Ducks only below the frequency; **Listen** plays just that band |
| **Phase** | Turns the phase of your sound against the kick, from 0 to 180° |
| **Invert** | Flips its polarity: another 180° |

**The display** shows your sound before (dim) and after the ducking, and the kick in coral.
**Wave** draws the real waveform; **Level** draws smoothed levels on the scale of the curve.

**Edit the curve in the display:** drag a point, drag the line to bend it, drag anywhere else
to stretch. Double-click adds or removes a point. Hold Shift to snap to 1/16. Edits are saved in
your project, one set per instance.

**Phase** matters where the kick and the bass sound at once: the tail of the kick while the bass
comes back, or a low Mix. Send the kick to the sidechain and turn it until the meter leans to
the right. The angle is exact at 60 Hz, smaller below and larger above, so it works best on a
bass that stays around one note. Bass notes that start at a different point each time will not
hold one reading. Turning the phase does not change how loud each frequency is, but it can raise
the peaks.

Knobs: Shift for fine control, double-click to reset. Drag the bottom right corner to resize.

## Next to Kickstart 2

Kickstart's figures come from its manual (v2.0.10); it was not run side by side.

| | Kickstart 2 | Duck Surgeon |
|---|---|---|
| Latency, Sync | 0 ms | 0 ms |
| Latency, MIDI | 6 ms (0 without anti-click) | **0 ms**, anti-click always on |
| Latency, Audio | 16 ms (10 without anti-click) | **0 ms** (see below) |
| Curve | Move the slope | **Edit every point and bend** |
| Matching the kick | By hand | **One click** |
| Lengths | 4 | **8** |
| Formats | VST2, VST3, AU, AAX | VST3, CLAP |

**What 0 ms means in Audio mode.** Kickstart delays the sound to duck exactly at the kick. Duck
Surgeon does not delay anything, so it ducks just after: it hears a kick in under 0.5 ms (up
to 1.5 ms when it lands on the tail of the last one), and Smooth then takes about 2 ms. For
ducking exactly on the kick use Sync, which knows where the beat is.

**CPU.** Share of one core on an Apple Silicon Mac, stereo at 48 kHz in 128-sample blocks
(`cargo bench`, engine only, without host overhead):

| | |
|---|---|
| Sync | 0.018% |
| Audio trigger | 0.027% |
| Sync + phase | 0.030% |
| Sync + band split | 0.052% |
| Everything, window open | 0.12% (plus drawing the window) |

**The window** costs far more than the sound: about 25% of one core while the song plays, and
close to nothing while it is stopped or the window is closed. The playhead moves at about 33
frames a second, and nothing is repainted unless it changed. That last part needs a patched copy
of a vizia crate, in `vendor/`.

Kickstart is a product of its own makers, who have nothing to do with this project.

## Build from source

You need [Rust](https://rustup.rs); on macOS also the Xcode command line tools.

```sh
./scripts/install-mac.sh        # build and install for your user (macOS)
cargo xtask bundle duck_plugin --release     # just build, into target/bundled
```

Releases: `scripts/release-mac.sh` (universal) and `scripts/release-windows.sh` (needs Inno
Setup 6). CI builds the Windows one on every push, and a `v*` tag publishes both.

To work on the UI without a DAW, this opens a window with a built-in bass and kick:

```sh
cargo run --release -p duck_plugin --features demo -- --backend dummy
```

## Known issues

- No Audio Unit, so no Logic Pro.
- Tried in a DAW only in Ableton Live on a Mac so far.
- Windows: never tried on a PC. CI builds the installer and runs pluginval, without the window.
- `scripts/validate.sh` skips four CLAP state tests that fail inside nih-plug, the same as in
  Kick Surgeon.
- pluginval now and then crashes while quitting, after reporting SUCCESS (once in about 80 runs).
  Kick Surgeon does the same, so it is probably in what they share: nih-plug, vizia or
  pluginval itself. The cause is not known. If `scripts/validate.sh` fails that way, run it again.
- Undo covers curve edits while the window is open; your DAW's undo covers the knobs.

## License

[GPL-3.0-or-later](LICENSE). Built with [NIH-plug](https://github.com/robbert-vdh/nih-plug) and
[vizia](https://github.com/vizia/vizia) (`vendor/vizia_baseview` is MIT). Poppins is under the
[SIL Open Font License](crates/duck-plugin/assets/fonts/OFL.txt).
