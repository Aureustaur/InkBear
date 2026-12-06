# InkBear

**Completely local painting and illustration in Rust. No account, no AI, no nonsense.**

InkBear is the painting studio of the Bear family: a fast, layer-based painting app with the
workflow of PaintTool SAI, Clip Studio Paint and Procreate. It sits beside ImageBear (the
raster and vector image editor) and CutBear (the vinyl cutting companion).

InkBear is a shell only. The document engine — sparse 256x256 copy-on-write tiles, the brush and
eraser stroke engine, blending, the compositor, the undo history and the PSD/RPSD readers and
writers — comes from ImageBear's `editor-core` crate. InkBear adds the painting experience:
tool rail, colour panel, brush presets, layer stack and canvas navigation.

## Requirements

- Rust 1.100.1 (edition 2024), the version the release is built with
- glibc 2.35 or newer to run a release binary: Ubuntu 22.04, Debian 12, Ubuntu 24.04, Fedora 39
  and up
- An ImageBear checkout at `../ImageBear`. The workspace depends on
  `../ImageBear/crates/editor-core` by path so both projects move together during development.
  To build against a fixed engine instead, point the `editor-core` dependency in the workspace
  `Cargo.toml` at a released tag of the ImageBear repository.

## Build and run

```bash
cargo run --release      # or: make run
make gate                # formatting, clippy with warnings denied, and tests
make install             # binary, desktop entry and icons under PREFIX (default /usr/local)
```

`make gate` also paints each starter preset onto a fixed small document and compares it with the
golden images in `crates/inkbear-app/tests/goldens/starters`, so a brush change cannot quietly
alter the stroke it makes. Regenerate them deliberately with
`UPDATE_GOLDENS=1 cargo test -p inkbear-app`.

`make install` accepts `DESTDIR` and `PREFIX` for packaging, for example
`make install DESTDIR=/tmp/stage PREFIX=/usr`. It installs `assets/inkbear-icon.svg` as the hicolor
icon, and the app loads `assets/inkbear-icon.png` for its window icon.

`make install-user` does the same into `~/.local` without root, and `make sync-enable` installs a
systemd user path unit that reruns it whenever `target/release/inkbear` is rebuilt, so a local
build becomes the launcher's InkBear on its own. `make sync-disable` removes it.

Both take `SYNC_SOURCE=asset` to install `release/inkbear-linux-x86_64` instead: the exact bytes
the pinned container builds for a release, refused if it no longer matches its sidecar. That is
how to try what a tag would ship; the host build stays the default. The switch is part of the
unit, so re-run `make sync-enable SYNC_SOURCE=asset` (and again without it) to move between them.
`inkbear --version` prints the version and the sha256 of the running binary, which is how to tell
which of the two the launcher is on.

The JPGs in `assets/` are the master art and the only originals, so keep them: the two SVGs and the
PNG are traced from them by `tools/vectorize-assets.sh` (needs ImageMagick, potrace and
rsvg-convert), which is also how to rebuild them after the art changes.

## The release asset

`make repro` builds the asset in the container pinned in `packaging/repro` instead of on this
machine, so the bytes do not depend on the host toolchain and two builds from a clean target
directory are identical. It writes `release/inkbear-linux-x86_64` and a sidecar holding the bare
sha256, which is the shape 0.1.0 and 0.2.0 shipped. The container is Debian bookworm at a dated
snapshot with rustc 1.100.1, which is also what sets the glibc 2.35 floor above; the script fails
if the finished binary starts asking for a newer glibc than that.

## Updates

Help, About InkBear can look for a newer release and install it. The check is off by default and
the switch is kept in `~/.config/inkbear/settings`; once it is on, InkBear asks github.com for the
newest release at most once a day, the time of the last check is kept beside the switch, and Check
for updates still asks immediately whenever you press it. The request goes through the system
`curl`, so the build itself gains no network stack, and only that one host is contacted.

Updating downloads `inkbear-linux-x86_64` and its `.sha256` from that release, refuses the file
unless the digest matches, and renames it over the running binary, so restart InkBear to run the
new one. The install directory has to be writable: a `~/.local` copy updates where it stands, while
a `/usr/local` copy reports that it needs root and has to be replaced by hand.

## What you can do

- **Paint** with a stabilised brush: size, opacity, flow, hardness, spacing, pressure-driven size
  and opacity, eight tip shapes, and the engine's twenty house brushes, filed under General,
  Calligraphy, Dry Media, Wet Media, Special and Pixel.
- **Wet blend** paint: raise the Wet blend slider and the brush picks colour up from the canvas as
  it travels, carrying it along the stroke, so one stroke blends what it crosses instead of only
  smudging it. The Wet Media category's Wet Blend preset starts there.
- **Select** with a marquee, a freehand lasso or the magic wand, adding, subtracting and
  intersecting with Shift, Alt and Ctrl. Strokes and fills are clipped to the selection, the
  outline animates as marching ants, and quick mask lets the brush paint the mask itself.
- **Shape the tip** with the full brush engine: size, opacity, flow, hardness, spacing,
  roundness, angle, scatter, grain texture and smoothing, over eight tip shapes. The bristle tip
  adds curl, hair count, strand length, taper, hair coverage and a fixed hair direction, which shape how fur-like its hairs run.
- **Save brushes** as presets: one readable text file plus a PNG thumbnail painted by the brush
  itself, in `~/.config/inkbear/presets`. Click one to load it, right-click to remove it, and the
  row lists each saved brush under the category it was saved with. Saving over a loaded preset
  replaces it, so renaming moves it instead of leaving a duplicate. The first run seeds
  Calligraphic, Chalk and Wet ink there; remove them like any other preset.
- **Smudge** paint with the engine's filter brush, reusing the current tip at its own strength.
- **Erase**, **fill** a tolerance-based region (sampled from the merged image), and **pick**
  colours straight off the canvas, with a sample radius for averaged picks.
- **Gradient** across the canvas with the engine's five shapes (linear, radial, angle, reflected,
  diamond), running from the picker colour to the background colour, clipped to the selection
  when there is one.
- **Layers**: add, duplicate, merge down, reorder, delete, hide, set opacity, lock alpha or clip a
  layer to the one below, and choose from the engine's 27 blend modes.
- **Navigate**: cursor-anchored zoom, pan with the middle button or Space, free canvas rotation,
  fit to window, and a brush ring shaped like the real nib (roundness and angle included).
- **Colour**: HSV field and hue strip, hex and RGB entry, editable swatch palette, foreground and
  background chips with X to swap them.
- **Undo and redo** through the engine's tile-diff history, which stays cheap because untouched
  tiles are shared copy-on-write.
- **Save** paintings as `.rpsd` (the family's layered format) and **export** PNG.

## Shortcuts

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

## Architecture

```
crates/inkbear-app   painting UI: eframe/egui shell, canvas texture uploader, panels, shortcuts
(core)               imagebear-editor-core: document, tiles, compositor, strokes, history, I/O
```

`crates/inkbear-app/src/canvas.rs` holds the view transform and a document-sized texture that is
patched only where the engine reports dirty tiles, so a stroke uploads the rectangles it touched
rather than the whole canvas.

## Design rules

These follow the ImageBear engineering charter, which InkBear shares:

- No AI, no telemetry, no accounts. All painting is local and deterministic. The one exception is
  the update check in Help, About InkBear: off unless you turn it on, at most one request a day to
  github.com, and nothing about you or your work in it.
- Pure Rust crates under MIT, Apache-2.0, BSD or Zlib licences only.
- Strict core/UI separation: the engine has zero `egui`, `eframe` or `rfd` dependencies, and
  InkBear adds no engine code of its own.
- No emojis in UI text, documentation, commit messages or release notes.

## Licence

Apache-2.0. See `LICENSE`.
