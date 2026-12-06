<div align="center">
  <a id="readme-top"></a>
  <h1>
    <img src="assets/inkbear-logo.svg" alt="InkBear" width="440" />
  </h1>

  **Completely local painting and illustration in Rust. No account, no AI, no nonsense.**

  [![Version: v0.4.0](https://img.shields.io/badge/Version-v0.4.0-success.svg)](https://github.com/morganlowe/InkBear/releases)
  [![License: Apache-2.0](https://img.shields.io/badge/License-Apache_2.0-blue.svg)](LICENSE)
  [![Platform: Linux x86_64](https://img.shields.io/badge/Platform-Linux_x86_64-orange.svg)](#install)
  [![Stack: Rust | egui](https://img.shields.io/badge/Stack-Rust_%7C_egui-red.svg)](#architecture)
  [![Local: No AI | No Telemetry](https://img.shields.io/badge/Local-No_AI_%7C_No_Telemetry-success.svg)](#why-inkbear)

  [**Releases**](https://github.com/morganlowe/InkBear/releases) - [**Report Bug**](https://github.com/morganlowe/InkBear/issues) - [**Request Feature**](https://github.com/morganlowe/InkBear/issues) - [**Security**](SECURITY.md)

  ---

  [Why InkBear](#why-inkbear) - [Features](#features) - [Formats](#supported-formats) - [Install](#install) - [Build](#build-from-source) - [Updates](#updates) - [Architecture](#architecture) - [Configuration](#configuration) - [Shortcuts](#keyboard-shortcuts) - [Security](#security-and-privacy) - [License](#license)
</div>

---

InkBear is the painting studio of the Bear family: a fast, layer-based painting app written in pure
Rust, with the workflow of PaintTool SAI, Clip Studio Paint and Procreate. It sits beside ImageBear,
the raster and vector image editor, and CutBear, the vinyl cutting companion.

InkBear is a shell only. The document engine — sparse 256 x 256 copy-on-write tiles, the brush and
eraser stroke engine, blending, the compositor, the undo history and the PSD/RPSD readers and
writers — comes from ImageBear's `editor-core` crate. InkBear adds the painting experience: tool
rail, colour panel, brush presets, layer stack and canvas navigation.

InkBear is completely local: no account, no AI, no cloud service, no upload step, and no telemetry.
The one network request it can make is an optional update check you turn on yourself; nothing about
your paintings leaves the machine.

## Which App Do I Need?

| Goal | Application |
| :--- | :--- |
| Paint and illustrate with a SAI or Clip Studio Paint style workspace | **InkBear** |
| Edit images, composites, vectors, text, and animation | [ImageBear](https://github.com/morganlowe/ImageBear) |
| Paint a piece, then finish it with image editing | Install both; save an RPSD in InkBear, then open it in ImageBear |
| Cut vinyl, make signs, or send jobs to a plotter | [CutBear](https://github.com/morganlowe/CutBear) |
| Edit a design and then cut it | Install both; save an RPSD or PSD in ImageBear, then open it in CutBear |

InkBear, ImageBear and CutBear are separate downloads with separate release notes. InkBear is the
painting-focused app at [github.com/morganlowe/InkBear](https://github.com/morganlowe/InkBear),
ImageBear is the image editor at
[github.com/morganlowe/ImageBear](https://github.com/morganlowe/ImageBear), and CutBear is the
completely local cutter application and CLI at
[github.com/morganlowe/CutBear](https://github.com/morganlowe/CutBear).

## Why InkBear?

Most painting apps assume an account, a subscription, a tablet service, or a cloud library. InkBear
takes the opposite approach:

- **Local and deterministic.** Strokes, blending, compositing, undo and every save run on your
  hardware. Files are never uploaded, and the only network request the app can make is the update
  check in Help, About InkBear, which is off until you turn it on.
- **Small and focused.** The application is a native `egui`/`eframe` shell over a reusable Rust
  engine, without a browser runtime or an Electron layer.
- **A painting workflow, not a wizard.** Tool rail, brush presets, layer stack, colour panel and
  canvas navigation follow the desktop painting apps you already know.
- **Engine and shell kept apart.** The engine has no `egui`, `eframe` or `rfd` dependency, and
  InkBear adds no engine code of its own, so a fix to tiles or blending reaches ImageBear too.
- **Files stay portable.** Layered PSD and RPSD open, RPSD saves with its layers intact, and PNG
  is there when a flat deliverable is what you need.

## Features

| Area | What is included |
| :--- | :--- |
| **Brushes** | Size, opacity, flow, hardness, spacing, roundness, angle, scatter, grain texture and smoothing over eight tip shapes, with a stabilised stroke. The bristle tip adds curl, hair count, strand length, taper, hair coverage and a fixed hair direction, which shape how fur-like its hairs run. |
| **Presets** | The engine's twenty house brushes, filed under General, Calligraphy, Dry Media, Wet Media, Special and Pixel, plus your own saved presets. |
| **Wet blending** | Raise the Wet blend slider and the brush picks colour up from the canvas as it travels, carrying it along the stroke, so one stroke blends what it crosses instead of only smudging it. The Wet Media category's Wet Blend preset starts there. |
| **Smudge and erase** | Smudge with the engine's filter brush, reusing the current tip at its own strength, and erase with the same tips the brush uses. |
| **Selections** | Marquee, freehand lasso and magic wand, adding, subtracting and intersecting with Shift, Alt and Ctrl. Strokes and fills are clipped to the selection, the outline animates as marching ants, and quick mask lets the brush paint the mask itself. |
| **Fill and colour picking** | Tolerance-based fill sampled from the merged image, and colour picking straight off the canvas with a sample radius for averaged picks. |
| **Gradients** | The engine's five shapes (linear, radial, angle, reflected, diamond), running from the picker colour to the background colour, clipped to the selection when there is one. |
| **Layers** | Add, duplicate, merge down, reorder, delete, hide, set opacity, lock alpha, clip a layer to the one below, and choose from the engine's 27 blend modes. |
| **Colour** | HSV field and hue strip, hex and RGB entry, an editable swatch palette, and foreground and background chips with X to swap them. |
| **Navigation** | Cursor-anchored zoom, pan with the middle button or Space, free canvas rotation, fit to window, and a brush ring shaped like the real nib, roundness and angle included. |
| **History** | Undo and redo through the engine's tile-diff history, which stays cheap because untouched tiles are shared copy-on-write. |
| **Files** | Open RPSD and PSD, save layered RPSD, export PNG. |

## Supported Formats

| Capability | Formats |
| :--- | :--- |
| **Open** | RPSD, PSD |
| **Save layered** | RPSD |
| **Export** | PNG |

RPSD is the family's native lossless layered format and the one InkBear saves. PSD support covers
layered reading for the features the engine implements; it is not a complete implementation of
every PSD feature. A painting started in InkBear is a layered RPSD you can carry into ImageBear for
retouching and back again.

## Install

### Prebuilt Releases

Download the latest build from the [Releases page](https://github.com/morganlowe/InkBear/releases).

| Platform | Asset | Run |
| :--- | :--- | :--- |
| Linux x86_64 | `inkbear-linux-x86_64` | `chmod +x inkbear-linux-x86_64` then run it |
| Linux x86_64 | `inkbear-linux-x86_64.sha256` | Bare sha256 of the binary; compare it with `sha256sum inkbear-linux-x86_64` |

The release is a single stripped Linux x86_64 binary. Running it needs glibc 2.35 or newer, which
covers Ubuntu 22.04, Debian 12, Ubuntu 24.04, Fedora 39 and up. `inkbear --version` prints the
version and the sha256 of the running binary, so a release build can be told apart from a local one.

### Linux Desktop Integration

`make install` puts the binary in `/usr/local/bin` and adds the desktop entry and both icon sizes:

```bash
git clone https://github.com/morganlowe/InkBear.git
cd InkBear
sudo make install
```

`make install-user` does the same into `~/.local` without root. Override the location with `PREFIX`
or `DESTDIR` when packaging, for example `make install DESTDIR=/tmp/stage PREFIX=/usr`.

`make sync-enable` installs a systemd user path unit that reruns `install-user` whenever
`target/release/inkbear` is rebuilt, so a local build becomes the launcher's InkBear on its own.
`make sync-disable` removes it.

Both take `SYNC_SOURCE=asset` to install `release/inkbear-linux-x86_64` instead: the exact bytes the
pinned container builds for a release, refused if it no longer matches its sidecar. That is how to
try what a tag would ship; the host build stays the default. The switch is part of the unit, so
re-run `make sync-enable SYNC_SOURCE=asset` (and again without it) to move between them.

## Build from Source

### Prerequisites

- Rust 1.100.1 or newer with Cargo (edition 2024), the version the release is built with
- The X11 and Wayland development headers an `eframe` application needs
- An ImageBear checkout at `../ImageBear`

On Debian or Ubuntu, install the windowing dependencies with:

```bash
sudo apt-get install -y \
  libxkbcommon-dev libwayland-dev libx11-dev libxcursor-dev \
  libxrandr-dev libxi-dev libgl1-mesa-dev
```

The workspace depends on `../ImageBear/crates/editor-core` by path so both projects move together
during development. To build against a fixed engine instead, point the `editor-core` dependency in
the workspace `Cargo.toml` at a released tag of the ImageBear repository.

### Build and Run

```bash
git clone https://github.com/morganlowe/InkBear.git
cd InkBear
cargo run --release      # or: make run
```

The binary is written to `target/release/inkbear`.

### Quality Gate

```bash
make gate
```

`make gate` runs formatting, Clippy with warnings denied, and the offline test suite. It also
paints each starter preset onto a fixed small document and compares it with the golden images in
`crates/inkbear-app/tests/goldens/starters`, so a brush change cannot quietly alter the stroke it
makes. Regenerate them deliberately with `UPDATE_GOLDENS=1 cargo test -p inkbear-app`.

The project is tested offline and uses permissively licensed crates. `cargo deny --all-features
--locked check` covers advisories, licences and sources.

### Release Asset

`make repro` builds the asset in the container pinned in `packaging/repro` instead of on this
machine, so the bytes do not depend on the host toolchain and two builds from a clean target
directory are identical. It writes `release/inkbear-linux-x86_64` and a sidecar holding the bare
sha256. The container is Debian bookworm at a dated snapshot with rustc 1.100.1, which is also what
sets the glibc 2.35 floor above; the script fails if the finished binary starts asking for a newer
glibc than that. The release workflow on a tag builds it the same way, uploads it, then downloads
what it uploaded to check the sidecar describes it.

### Brand Assets

The JPGs in `assets/` are the master art and the only originals, so keep them: the two SVGs and the
PNG are traced from them by `tools/vectorize-assets.sh` (needs ImageMagick, potrace and
rsvg-convert), which is also how to rebuild them after the art changes.

## Updates

Help, About InkBear can look for a newer release and install it. The check is off by default and the
switch is kept in `~/.config/inkbear/settings`; once it is on, InkBear asks github.com for the newest
release at most once a day, the time of the last check is kept beside the switch, and Check for
updates still asks immediately whenever you press it. The request goes through the system `curl`, so
the build itself gains no network stack, and only that one host is contacted.

Updating downloads `inkbear-linux-x86_64` and its `.sha256` from that release, refuses the file
unless the digest matches, and renames it over the running binary, so restart InkBear to run the new
one. The install directory has to be writable: a `~/.local` copy updates where it stands, while a
`/usr/local` copy reports that it needs root and has to be replaced by hand.

## Architecture

```text
crates/inkbear-app   painting UI: eframe/egui shell, canvas texture uploader, panels, shortcuts
(core)               imagebear-editor-core: document, tiles, compositor, strokes, history, I/O
```

`editor-core` has no `egui`, `eframe` or `rfd` dependency; InkBear is a thin shell over the same
document operations ImageBear uses, and adds no engine code of its own.

`crates/inkbear-app/src/canvas.rs` holds the view transform and a document-sized texture that is
patched only where the engine reports dirty tiles, so a stroke uploads the rectangles it touched
rather than the whole canvas.

## Configuration

Settings follow `XDG_CONFIG_HOME`, defaulting to `~/.config`:

| Path | Contents |
| :--- | :--- |
| `~/.config/inkbear/settings` | The update check switch and the time of the last check |
| `~/.config/inkbear/presets` | Saved brush presets: one readable text file plus a PNG thumbnail painted by the brush itself |

The first run seeds Calligraphic, Chalk and Wet ink into the presets folder; remove them like any
other preset. Click a preset to load it, right-click to remove it, and the row lists each saved
brush under the category it was saved with. Saving over a loaded preset replaces it, so renaming
moves it instead of leaving a duplicate.

## Keyboard Shortcuts

| Key | Action |
| --- | --- |
| `B` `E` `G` `D` `S` `I` `H` | Brush, Eraser, Fill, Gradient, Smudge, Colour picker, Pan |
| `M` `L` `W` | Marquee, Lasso, Magic wand |
| `Shift` / `Alt` / `Ctrl` while dragging | Add to, subtract from, or intersect the selection |
| `Ctrl+A` `Ctrl+D` `Ctrl+Shift+I` | Select all, deselect, invert |
| `Q` | Quick mask: paint the selection with the brush |
| `X` | Swap the foreground and background colours |
| `[` `]` | Brush size down / up |
| `Space` + drag, middle drag | Pan the canvas |
| Wheel | Zoom about the cursor |
| `Alt` + click | Sample a colour without leaving the brush |
| Right-drag, or a pen's barrel button | Erase for as long as the button is held |
| `R` + drag | Turn the canvas under the pointer |
| `F` | Fit to window |
| `Shift+M` | Flip the view for a proportion check; no pixel changes |
| `Ctrl+Z`, `Ctrl+Y` | Undo, redo |
| `Ctrl+N` `Ctrl+O` `Ctrl+S` `Ctrl+Shift+S` `Ctrl+E` | New, open, save, save as, export PNG |

## Security and Privacy

InkBear has no account system, telemetry, or AI, and no cloud service. Documents are parsed and
written locally. Its only network request is the opt-in update check, which asks GitHub for the
latest release tag, downloads from that release only if you press Update, and sends nothing about
the document. The engine, and with it the PSD and RPSD readers and writers, lives in ImageBear; the
InkBear-specific surfaces are the canvas texture upload, path handling, and resource growth on very
large canvases.

Report a suspected vulnerability privately through
[GitHub Security Advisories](https://github.com/morganlowe/InkBear/security/advisories/new). See
[SECURITY.md](SECURITY.md) for supported versions and scope.

## License

InkBear is released under the [Apache License 2.0](LICENSE).

InkBear is an independent project and is not affiliated with, endorsed by, or sponsored by any
other painting application vendor.

<div align="right"><a href="#readme-top">Back to top</a></div>
