# Changelog

## 0.4.2

### Changed

- Updated GitHub repository references and metadata for the migration to `Aureustaur/InkBear`.
- Updated the update checker in `crates/inkbear-app/src/updates.rs` to follow multi-hop HTTP redirects (`-L` with `%{url_effective}`) so release checks survive repository transfers.

## 0.4.1

No application change; this release carries documentation corrections.

### Changed

- The README is laid out like ImageBear's: a logo banner, version and licence badges, a linked
  contents line, and tables for features, formats, install and configuration. It also states the
  formats correctly, with PSD as an open-only format, RPSD as what InkBear saves and PNG as the
  export.
- `SECURITY.md` names 0.4.x as the supported line.

## 0.4.0

### Added

- An optional update check in Help, About InkBear, off until it is turned on: one request to
  github.com for the newest release, at most once a day, made through the system `curl` so the
  build gains no network stack. The switch and the time of the last check are kept in
  `~/.config/inkbear/settings`, the manual Check button is unaffected, and the window says when a
  newer release exists.
- An Update button that downloads that release's binary and its sidecar, refuses the file unless
  the digest matches, and replaces the running binary in one atomic rename, then asks for a restart.

## 0.3.0

The same painting app as 0.2.0, rebuilt so the released binary can be reproduced and started on
current stable distributions. Nothing in the canvas, the brush engine, the layers or the file
formats changed.

### Changed

- Release assets are built in a pinned container (`packaging/repro`) instead of on a developer
  machine or a CI runner: Debian bookworm fixed by image digest, a dated Debian snapshot, rustc
  1.100.1 fixed by tarball digest, and the source paths remapped out of the binary. `make repro`
  produces the bytes attached to the release.
- The asset needs glibc 2.35 instead of 2.44, so it starts on Ubuntu 22.04, Debian 12, Ubuntu
  24.04, Fedora 39 and newer instead of only on rolling Arch. The build script reads the
  requirement back off the finished binary and fails if it rises above that floor.
- CI runs formatting, clippy, tests and the release build against Rust 1.100.1 rather than
  `stable`, and formats only InkBear's own package so the engine's formatting is not this
  repository's problem.
- The desktop entry describes the app as a completely local painting studio with no account and no
  AI.

### Added

- A release workflow that builds the asset for a tag in the same container and attaches the binary
  and its digest sidecar, then downloads them again to check the sidecar describes what was
  uploaded.
- `inkbear --version` prints the version and the sha256 of the running binary, so the installed copy
  can be matched against the host build or the container asset without running anything else.
- A Help, About InkBear window with the version, a one-line description and the same digest, so the
  installed copy says which build it is without leaving the app.

## 0.2.0

Fur and hair reach the brush panel: the engine's bristle settings, a Fixed direction with a Hair
angle that survives preset loads, the full preset shelf, and a traced icon and logo.

### Added

- Curl, Hairs, Strand length, Taper and Coverage sliders in the brush panel when the Bristle tip is
  chosen, backed by the engine's new settings and saved with presets under the `curl`, `hairs`,
  `strand`, `taper` and `coverage` keys, plus a Fixed direction box and Hair angle slider saved as
  `hair_dir`.
- The brush panel gains the engine's Fur & Scales and Manga presets, and two new tip shapes pick
  up the marks behind them: Bristle, whose hairs make fur, and Halftone, a dot screen for tone.
- New icon and logo, traced from the JPG art to SVG with `tools/vectorize-assets.sh`. The icon
  fills its tile edge to edge, installs as the hicolor icon and is also the window icon. The logo
  ships as `assets/inkbear-logo.svg`.

### Changed

- Wet blend brush: `BrushSettings::wet_mix` makes the engine pick colour up from the canvas and
  carry it into the paint along the stroke, with a Wet blend slider in the brush panel and a
  Wet Blend preset under Wet Media. A dry brush paints exactly as before.
- The quick preset row carries the engine's thirteen house brushes, grouped under their categories
  (General, Calligraphy, Dry Media, Wet Media, Special, Pixel) instead of five hand-written
  brushes.
- Saved presets record their category and are listed under it, so a variant sits beside its
  family, and old preset files without one read as Custom.
- Saving over a loaded preset replaces it in place, including a rename, which no longer leaves
  the old file behind as a stale duplicate.

## 0.1.0

First release. InkBear is the painting shell over ImageBear's `editor-core`, so document storage,
stroke math, blending, history and the layered file formats are shared with the rest of the family.

### Added

- Tool rail: brush, eraser, tolerance paint bucket (sampled from the merged image), colour picker
  and canvas pan.
- Selections: rectangular marquee, freehand lasso and magic wand, each replacing, adding,
  subtracting or intersecting (Shift, Alt, Ctrl). Strokes and fills clip to the selection, the
  outline animates as marching ants, and quick mask lets the brush paint the mask with a red
  rubylith over what stays unselected.
- Brush presets saved to `~/.config/inkbear/presets` as a readable text file plus a PNG
  thumbnail painted by the brush, listed in the panel with the thumbnail and removable from it.
  The first run seeds Calligraphic, Chalk and Wet ink into that folder, so the row is usable
  before the painter has saved anything.
- Smudge tool over the engine's filter brush, taking the current tip's size and hardness.
- Gradient tool with the engine's five shapes (linear, radial, angle, reflected, diamond), drawn
  by dragging from the picker colour to the background colour and clipped to the selection.
- Lock-alpha and clipping-mask toggles for the active layer; the engine already honours both in
  strokes, fills and gradients.
- Nib-shaped brush ring that follows roundness and angle, a pressure response curve, a sample
  radius for the eyedropper, X to trade the foreground and background colours, and all 27 blend
  modes on the brush.
- Brush tip controls for roundness, angle, scatter and grain texture, with smoothing exposed as
  its own slider.
- Brush engine controls: size, opacity, flow, hardness, spacing, stabiliser, pressure-driven size
  and opacity, six tip shapes, and Pencil, Ink, Marker, Airbrush and Watercolour presets.
- Layer stack: add, duplicate, merge down, reorder, delete, visibility, opacity and the engine's
  27 blend modes.
- Canvas: cursor-anchored zoom, pan, free rotation, fit to window and a brush-size ring.
- Dirty-tile texture upload: strokes composite and upload only the 256x256 tiles they touch.
- HSV colour picker with hue strip, hex and RGB entry, and an editable swatch palette.
- Undo and redo through the engine's copy-on-write tile-diff history.
- Open and save `.rpsd` paintings and export PNG.
- Keyboard shortcuts for every tool and file action.
