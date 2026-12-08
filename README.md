<div align="center">
  <a id="readme-top"></a>
  <h1>
    <img src="assets/inkbear-logo.svg" alt="InkBear" width="440" />
  </h1>

  **Completely local painting and illustration in Rust. No account, no AI, no nonsense.**

  [![Version: v0.4.2](https://img.shields.io/badge/Version-v0.4.2-success.svg)](https://github.com/Aureustaur/InkBear/releases)
  [![License: Apache-2.0](https://img.shields.io/badge/License-Apache_2.0-blue.svg)](LICENSE)
  [![Platform: Linux x86_64](https://img.shields.io/badge/Platform-Linux_x86_64-orange.svg)](#install)
  [![Stack: Rust | egui](https://img.shields.io/badge/Stack-Rust_%7C_egui-red.svg)](#architecture)
  [![Local: No AI | No Telemetry](https://img.shields.io/badge/Local-No_AI_%7C_No_Telemetry-success.svg)](#why-inkbear)

  [**Releases**](https://github.com/Aureustaur/InkBear/releases) · [**Report Bug**](https://github.com/Aureustaur/InkBear/issues) · [**Request Feature**](https://github.com/Aureustaur/InkBear/issues) · [**Security**](SECURITY.md)

  ---

  [Why InkBear](#why-inkbear) · [Bear Family](#which-app-do-i-need) · [Features](#features) · [Formats](#supported-formats) · [Install](#install) · [Build](#build-from-source) · [Updates](#updates) · [Architecture](#architecture) · [Shortcuts](#keyboard-shortcuts) · [FAQ](#faq) · [Security](#security-and-privacy) · [License](#license--acknowledgements)
</div>

---

InkBear is the painting studio of the Bear family: a fast, layer-based painting and illustration app written in pure Rust, with the workflow of PaintTool SAI, Clip Studio Paint, and Procreate. It sits beside [ImageBear](https://github.com/Aureustaur/ImageBear), the raster and vector image editor, and [CutBear](https://github.com/Aureustaur/CutBear), the sign-vinyl cutting companion.

InkBear is a focused painting shell only. The document engine — sparse 256 x 256 copy-on-write tiles, the brush and eraser stroke engine, wet blending, the compositor, undo history, and RPSD/PSD readers and writers — comes from ImageBear's `editor-core` crate. InkBear adds the illustration workspace: tool rail, colour panel, brush presets, layer stack, and canvas navigation.

InkBear is completely local: no account, no AI, no cloud service, no upload step, and no telemetry. The single network request it can make is an optional update check you turn on yourself; nothing about your paintings leaves the machine.

## Which App Do I Need?

InkBear, [ImageBear](https://github.com/Aureustaur/ImageBear), and [CutBear](https://github.com/Aureustaur/CutBear) form the Bear family of local-first creative tools, sharing ImageBear's `editor-core` document engine with separate downloads and release notes:

| Goal | Application |
| :--- | :--- |
| Paint and illustrate with a SAI or Clip Studio Paint style workspace | **InkBear** |
| Edit images, composites, vectors, text, and animation | **[ImageBear](https://github.com/Aureustaur/ImageBear)** |
| Paint a piece, then finish it with image editing | Install both; save an RPSD in InkBear, then open it in ImageBear |
| Cut vinyl, make signs, or send jobs to a plotter | **[CutBear](https://github.com/Aureustaur/CutBear)** |
| Edit a design and then cut it | Install both; save an RPSD or PSD in ImageBear, then open it in CutBear |

---

## Why InkBear?

Most painting apps assume an account, a subscription, a tablet driver daemon, or a cloud library. InkBear takes the opposite approach:

> **Core Philosophy:** Responsive, stabilized brushwork + shared `editor-core` CoW tiles + zero-bloat native Rust shell.

* **Local and deterministic:** Strokes, wet blending, compositing, undo, and every save run on your hardware. Files are never uploaded, and the only network request the app can make is the opt-in update check in **Help > About InkBear** (off until you enable it).
* **Small and focused:** Built as a native `egui`/`eframe` shell over a reusable Rust engine, without a browser runtime or an Electron layer.
* **A painting workflow, not a wizard:** Tool rail, brush presets, layer stack, colour panel, and cursor-anchored canvas rotation/zoom follow the desktop painting apps you already know.
* **Engine and shell kept apart:** `editor-core` has no `egui`, `eframe`, or `rfd` dependency, and InkBear adds no engine code of its own, so fixes to tiles, brushes, or blending reach ImageBear too.
* **Files stay portable:** Layered PSD and RPSD open, RPSD saves with its layers intact, and PNG is ready when a flat deliverable is needed.

---

## Architecture

InkBear delegates all document state, brush math, and file I/O to ImageBear's `editor-core` crate while managing viewport transforms and dirty-tile texture uploads in `inkbear-app`:

```mermaid
flowchart TD
    UI["inkbear-app<br/>(eframe/egui Painting Shell, Presets &amp; Shortcuts)"] --> Canvas["Canvas &amp; View Transform<br/>(Dirty-Rect Partial Texture Uploader)"]
    UI --> Core["imagebear-editor-core<br/>(../ImageBear/crates/editor-core)"]

    subgraph SharedEngine["Shared Document Engine"]
        Core --> Tiles["Sparse 256x256 CoW Tiles<br/>(Tile-Diff Undo/Redo)"]
        Core --> Strokes["Stabilized Brush, Bristle &amp; Wet Blend Engine"]
        Core --> Comp["Layer Stack &amp; 27 Blend Modes"]
        Core --> IO["RPSD / PSD Open, RPSD Save &amp; PNG Export"]
    end
```

```text
crates/inkbear-app    painting UI: eframe/egui shell, canvas texture uploader, panels, shortcuts
(core)                imagebear-editor-core: document, tiles, compositor, strokes, history, I/O
```

`crates/inkbear-app/src/canvas.rs` holds the view transform and a document-sized GPU texture patched strictly where `editor-core` reports dirty tiles, so every brush stroke uploads only the rectangles it touched rather than the whole canvas.

<div align="right"><a href="#readme-top">↑ Back to top</a></div>

---

## Features

| Area | What is included |
| :--- | :--- |
| **Brushes** | Size, opacity, flow, hardness, spacing, roundness, angle, scatter, grain texture, and smoothing over eight tip shapes, with a stabilised stroke. The bristle tip adds curl, hair count, strand length, taper, hair coverage, and a fixed hair direction. |
| **Presets** | The engine's twenty house brushes, filed under General, Calligraphy, Dry Media, Wet Media, Special, and Pixel, plus your own saved presets. |
| **Wet blending** | Raise the **Wet blend** slider and the brush picks colour up from the canvas as it travels, carrying it along the stroke so one stroke blends what it crosses instead of only smudging it (see the Wet Media category's *Wet Blend* preset). |
| **Smudge & erase** | Smudge with the engine's filter brush (reusing the current tip at its own strength) and erase with the same tips the brush uses. |
| **Selections** | Marquee, freehand lasso, and magic wand — adding, subtracting, and intersecting with `Shift`, `Alt`, and `Ctrl`. Strokes and fills clip to the selection, marching ants animate the outline, and quick mask lets the brush paint the mask itself. |
| **Fill & colour picking** | Tolerance-based fill sampled from the merged image, plus on-canvas colour picking with a sample radius for averaged picks. |
| **Gradients** | Five shapes (linear, radial, angle, reflected, diamond) from foreground to background colour, clipped to the selection when active. |
| **Layers** | Add, duplicate, merge down, reorder, delete, hide, set opacity, lock alpha, clip a layer to the one below, and choose from the engine's 27 blend modes. |
| **Colour** | HSV field and hue strip, hex and RGB entry, an editable swatch palette, and foreground/background chips with `X` to swap them. |
| **Navigation & History** | Cursor-anchored zoom, pan with middle button or `Space`, free canvas rotation, fit to window, horizontal proportion flip, brush ring shaped like the real nib (roundness and angle included), and CoW tile-diff undo/redo. |

---

## Supported Formats

| Capability | Formats |
| :--- | :--- |
| **Open** | RPSD, PSD |
| **Save layered** | RPSD |
| **Export** | PNG |

RPSD is the Bear family's native lossless layered format and the format InkBear saves. PSD support covers layered reading for the features the engine implements; it is not a complete implementation of every PSD feature. A painting started in InkBear is a layered RPSD you can carry into [ImageBear](https://github.com/Aureustaur/ImageBear) for retouching and back again.

<div align="right"><a href="#readme-top">↑ Back to top</a></div>

---

## Install

### Prebuilt Releases

Download the latest build from the [**GitHub Releases**](https://github.com/Aureustaur/InkBear/releases) page:

| Platform | Asset | Run |
| :--- | :--- | :--- |
| Linux x86_64 | `inkbear-linux-x86_64` | `chmod +x inkbear-linux-x86_64 && ./inkbear-linux-x86_64` |
| Linux x86_64 (SHA-256) | `inkbear-linux-x86_64.sha256` | Bare SHA-256 digest; verify with `sha256sum inkbear-linux-x86_64` |

The release is a single stripped Linux x86_64 binary requiring glibc 2.35 or newer (Ubuntu 22.04+, Debian 12+, Fedora 39+). Run `inkbear --version` to print the version and SHA-256 digest of the running binary.

### Linux Desktop Integration

`make install` installs the binary to `/usr/local/bin` along with the desktop entry and both icon sizes:

```bash
git clone https://github.com/Aureustaur/InkBear.git
cd InkBear
sudo make install
```

Run `make install-user` to install into `~/.local` without root, or override `PREFIX` / `DESTDIR` when packaging (`make install DESTDIR=/tmp/stage PREFIX=/usr`).

<details>
<summary><strong>Auto-Syncing Launcher Builds (`make sync-enable` / `SYNC_SOURCE=asset`) (Click to expand)</strong></summary>
<br />

`make sync-enable` installs a systemd user path unit that re-runs `install-user` whenever `target/release/inkbear` is rebuilt, keeping your application launcher pointed at your latest local build (`make sync-disable` removes it).

Both targets accept `SYNC_SOURCE=asset` to install `release/inkbear-linux-x86_64` instead — the exact reproducible container build, verified against its `.sha256` sidecar before installation. Re-run `make sync-enable SYNC_SOURCE=asset` (or without it) to switch between container and host builds.

</details>

---

## Build from Source

### Prerequisites

* **Rust** `1.100.1` or newer with Cargo (edition 2024 — the pinned release toolchain version)
* **Linux:** X11 and Wayland development headers for `eframe`
  ```bash
  sudo apt-get install -y \
    libxkbcommon-dev libwayland-dev libx11-dev libxcursor-dev \
    libxrandr-dev libxi-dev libgl1-mesa-dev
  ```
* **Sibling `ImageBear` checkout** at `../ImageBear`

The workspace depends on `../ImageBear/crates/editor-core` by path so both projects move together during development. To build against a fixed engine instead, point the `editor-core` dependency in `Cargo.toml` at a released tag of the `ImageBear` repository.

### Build, Run & Quality Gate

```bash
git clone https://github.com/Aureustaur/InkBear.git
cd InkBear
cargo run --release      # or: make run
```

The compiled binary is written to `target/release/inkbear`. Verify formatting, Clippy (`-D warnings`), offline tests, and starter brush goldens with:

```bash
make gate
```

<details>
<summary><strong>Quality Gate Details, Reproducible Container Builds &amp; Brand Assets (Click to expand)</strong></summary>
<br />

* **Starter brush goldens:** `make gate` paints each starter preset onto a fixed canvas and compares pixel-for-pixel against `crates/inkbear-app/tests/goldens/starters`. Regenerate deliberately with `UPDATE_GOLDENS=1 cargo test -p inkbear-app`.
* **License & advisory audit:** Run `cargo deny --all-features --locked check` to verify advisories, licenses, and sources.
* **Reproducible release binary (`make repro`):** Builds `release/inkbear-linux-x86_64` and its `.sha256` sidecar inside the pinned Debian bookworm container (`packaging/repro`, `rustc 1.100.1`), enforcing the glibc 2.35 floor so clean builds produce identical bytes.
* **Brand artwork:** The JPGs in `assets/` are the master originals. Both SVGs and `assets/inkbear-icon.png` are traced from them via `tools/vectorize-assets.sh` (requires ImageMagick, `potrace`, and `rsvg-convert`).

</details>

<div align="right"><a href="#readme-top">↑ Back to top</a></div>

---

## Updates

Open **Help > About InkBear** to check for a newer release and install it. The check is off by default; once enabled, InkBear queries `github.com` at most once per day (storing the timestamp beside the switch), while **Check for updates** checks immediately on demand. The request uses the system `curl` binary so the executable itself carries no embedded network stack, and only `github.com` is contacted.

Updating downloads `inkbear-linux-x86_64` and its `.sha256` sidecar from the release, verifies the digest before replacing the binary, and prompts you to restart InkBear. Installs in `~/.local` update in place; system `/usr/local` installs require root and must be replaced manually.

---

## Configuration

Settings and presets follow `XDG_CONFIG_HOME` (defaulting to `~/.config`):

| Path | Contents |
| :--- | :--- |
| `~/.config/inkbear/settings` | Update check toggle and timestamp of the last check |
| `~/.config/inkbear/presets` | Saved brush presets (plain text definition + brush-painted PNG thumbnail) |

First run seeds *Calligraphic*, *Chalk*, and *Wet ink* into `presets`. Click a preset to load it, right-click to remove it, or save over a loaded preset to update or rename it cleanly without duplicates.

---

## Keyboard Shortcuts

<details>
<summary><strong>Full Keyboard Shortcut Reference (Click to expand)</strong></summary>
<br />

| Key | Action |
| :--- | :--- |
| `B` / `E` / `G` / `D` / `S` / `I` / `H` | Brush, Eraser, Fill, Gradient, Smudge, Colour picker, Pan |
| `M` / `L` / `W` | Marquee, Lasso, Magic wand |
| `Shift` / `Alt` / `Ctrl` while dragging | Add to, subtract from, or intersect the selection |
| `Ctrl+A` / `Ctrl+D` / `Ctrl+Shift+I` | Select all, deselect, invert |
| `Q` | Quick mask (paint the selection with the brush) |
| `X` | Swap foreground and background colours |
| `[` / `]` | Brush size down / up |
| `Space` + drag / middle drag | Pan the canvas |
| Wheel | Zoom about the cursor |
| `Alt` + click | Sample colour without leaving the brush |
| Right-drag or pen barrel button | Erase while held |
| `R` + drag | Rotate the canvas under the pointer |
| `F` | Fit to window |
| `Shift+M` | Flip the view horizontally for proportion checks (no pixel changes) |
| `Ctrl+Z` / `Ctrl+Y` | Undo / Redo |
| `Ctrl+N` / `Ctrl+O` / `Ctrl+S` / `Ctrl+Shift+S` / `Ctrl+E` | New, Open, Save, Save As, Export PNG |

</details>

<div align="right"><a href="#readme-top">↑ Back to top</a></div>

---

## FAQ

<details>
<summary><strong>Does InkBear send my artwork or telemetry anywhere?</strong></summary>
<br />

No. InkBear has no account system, no telemetry, no generative AI, and no cloud sync. The only network feature is the opt-in update check in **Help > About InkBear** (disabled by default), which invokes system `curl` solely to query GitHub Releases.

</details>

<details>
<summary><strong>Why does building from source require a sibling ImageBear checkout?</strong></summary>
<br />

InkBear is a pure painting shell over ImageBear's `editor-core` crate (`../ImageBear/crates/editor-core`). Keeping the path dependency lets brushes, blending, tiles, and RPSD/PSD fixes stay unified across both apps. You can point `Cargo.toml` at a released `ImageBear` git tag if you prefer a standalone build.

</details>

<details>
<summary><strong>How do I move artwork between InkBear, ImageBear, and CutBear?</strong></summary>
<br />

Save your painting as an `.rpsd` file in InkBear and open it directly in [ImageBear](https://github.com/Aureustaur/ImageBear) for adjustments, filters, layer styles, or text — or export to `.psd`/`.rpsd` from ImageBear and open it in [CutBear](https://github.com/Aureustaur/CutBear) for vinyl cutting.

</details>

<details>
<summary><strong>What Linux systems can run the prebuilt binary?</strong></summary>
<br />

The prebuilt `inkbear-linux-x86_64` binary is built inside a pinned Debian bookworm container and requires glibc 2.35 or newer (Ubuntu 22.04+, Debian 12+, Fedora 39+, Arch/CachyOS, and similar distributions).

</details>

---

## Contributing

Bug reports, security reviews, and pull requests are welcome at [github.com/Aureustaur/InkBear](https://github.com/Aureustaur/InkBear).

1. Fork the repository alongside a matching `ImageBear` checkout and create a feature branch.
2. Keep engine/tile/stroke changes in `ImageBear/crates/editor-core` and UI/preset changes in `crates/inkbear-app`.
3. Run `make gate` before submitting a Pull Request against `main`.

## Security and Privacy

InkBear has no account system, telemetry, or AI, and no cloud service. Documents are parsed and written locally. Its only network request is the opt-in update check, which asks GitHub for the latest release tag, downloads from that release only if you press **Update**, and sends nothing about the document. The engine, including the PSD and RPSD readers and writers, lives in ImageBear; InkBear-specific surfaces are canvas texture upload, path handling, and resource growth on very large canvases.

Report a suspected vulnerability privately through [GitHub Security Advisories](https://github.com/Aureustaur/InkBear/security/advisories/new). See [SECURITY.md](SECURITY.md) for supported versions and scope.

---

## License & Acknowledgements

Copyright © 2026 **Aureus K'Tharr**. Licensed under the **[Apache License, Version 2.0](LICENSE)**.

InkBear is an independent project and is not affiliated with, endorsed by, or sponsored by any other painting application vendor.

<details>
<summary><strong>View Full Acknowledgements, AI Collaborators &amp; Open-Source Stack (Click to expand)</strong></summary>
<br />

### Primary Author & Systems Architecture
* **Aureus K'Tharr** — Creator, systems architecture, painting workflow design, multi-platform packaging, and engineering direction.
* **Aureus K'Tharr** — Testing, packaging, and UI engineering.

### AI Model Collaborators
*Note: InkBear itself ships with zero AI, ML inference, or cloud calls. The models below assisted during development and verification only.*

* **Google Gemini Models** — Google Antigravity agentic orchestration, Gemini Pro and Gemini Flash for architectural reasoning, brush/UI implementation, and verification workflows.
* **OpenAI ChatGPT & Codex CLI** — Systems engineering, debugging, refactoring, and core implementation.
* **Anthropic Claude Models** — Deep analytical reasoning, architectural synthesis, and test scaffolding.
* **Proton Lumo** — Privacy-first collaborative peer and debugging partner.
* **Local Ollama Models** — `llama3.2:3b`, `qwen2.5-coder:7b`, and `qwen2.5-coder:14b` running offline on local hardware for code review, test scaffolding, and syntax verification.

### Core Technologies, Languages & Runtimes
* **Rust Ecosystem:** [Rust](https://www.rust-lang.org/) (2024 edition), [`eframe` / `egui`](https://github.com/emilk/egui), `rfd`, `sha2`, and ImageBear's `imagebear-editor-core` engine.
* **Platform Packaging & Tooling:** Reproducible Debian bookworm container builds (`packaging/repro`), Linux desktop integration (`Makefile`), systemd user sync units, and GitHub Actions.

### Reference Dev Machine ("Frank")
| Component | Specification |
| :--- | :--- |
| **System** | ASUS ProArt PX13 (13-inch laptop) |
| **CPU** | AMD Ryzen AI 9 HX 370 (12 cores / 24 threads, Radeon 890M iGPU) |
| **GPU** | NVIDIA GeForce RTX 4050 Laptop GPU (6 GB VRAM) |
| **Memory** | 32 GB System RAM |
| **Storage** | 2 TB NVMe SSD |
| **Operating System** | CachyOS Linux (Arch-based, KDE Plasma) |

</details>

<div align="center">
  <br />
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/bear-built-logo-dark.png" />
    <source media="(prefers-color-scheme: light)" srcset="assets/bear-built-logo-light.png" />
    <img src="assets/bear-built-logo-dark.png" alt="Bear Built" width="180" />
  </picture>
  <p><strong>Created and Engineered by Aureus K'Tharr</strong></p>
  <p><a href="#readme-top">↑ Back to top</a></p>
</div>
