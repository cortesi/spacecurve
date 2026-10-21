# Scurve GUI

Interactive space-filling curve visualization GUI library and web application.

This crate provides the GUI components for space-filling curve visualization. It can be used as a library by other applications (like the `scurve` CLI) or run directly as a web application.

## Features

- **Curve atlas**: Switch between 2D, rotating 3D, and AllRGB previews of every available curve. Open a card to explore that curve in the selected mode.
- **AllRGB**: A progressive preview of the curve's complete 4096 × 4096 RGB image, sampled at the displayed image size.
- **Complete GUI functionality**: Interactive 2D and 3D curve visualizations
- **Web-first design**: Optimized for WebGL2 rendering in browsers
- **Library interface**: Can be imported by other Rust applications
- **Multiple curve types**: Support for various space-filling curve algorithms
- **Responsive design**: Adapts to different screen sizes

## Usage

### Atlas modes

The atlas keeps the same card layout in each mode. Its 2D paths are static;
3D paths rotate once in about eighteen seconds, independently of the individual
curve's pause and speed settings. Moore's 3D and AllRGB cards show "2D only" and
open its planar view. The Atlas breadcrumb restores the gallery's selected mode.

AllRGB cards share a sampling budget and compute only while their image is
visible. Each image refines to its displayed logical size. Scrolling away or
changing mode suspends the work; returning reuses the cached preview.

### AllRGB previews

AllRGB pairs the same curve's 2D pixel ordering with its 3D RGB ordering:
`image[curve_2d(i)] = RGB(curve_3d(i))`. For example, Z-order uses a 4096 × 4096
planar traversal and a 256 × 256 × 256 RGB traversal, matched by traversal index.
The full image contains each of the 16,777,216 colours once. Moore has no AllRGB
view because its implementation supports only two dimensions.

The preview samples the full image once per logical display pixel. A 600 × 600
image stops after 360,000 samples, including on Retina displays. Its resolution
is capped by the full image and the GPU's texture limit. Small views therefore
compute fewer colours; they do not contain the entire colour set. Samples use
the centres of their source footprints, so fine patterns can alias at small sizes.

The image starts coarse and refines in short batches. Each preview pixel is
computed once, including pixels from the coarse passes. Changing tabs suspends
the work and retains the current image. A curve change replaces it; resizing
waits for the window size to settle before starting a new preview.

Ternary curves use the same uniform coordinate embedding and rank ordering as
the CLI's full AllRGB renderer. The sampler counts cells within recursive
subcubes, with bounded caches, instead of enumerating and sorting the full
pixel and colour grids.

### As a Library
Add to your `Cargo.toml`:
```toml
[dependencies]
scurve-gui = { path = "../scurve-gui" }
```

Then call the GUI function:
```rust
scurve_gui::gui()?;
```

### Web Application
1. **Install or update the web stack (run from the repository root):**
   ```bash
   cargo xtask web setup
   ```
   This updates the wasm-bindgen family of project dependencies to the latest
   compatible releases, installs the latest `wasm-bindgen-cli`, and rebuilds
   `wasm-server-runner` from current upstream source with updated dependencies
   (requires Git). Commit the resulting `Cargo.lock` changes. Use this to
   resolve version mismatches by upgrading the stack together.

2. **Run development server (run from the repository root):**
   ```bash
   cargo xtask web serve
   ```

   Open `http://127.0.0.1:1334` in your browser. This path uses
   `wasm-server-runner`, not the standalone `wasm-bindgen` binary.

## Dependencies

### Core Dependencies
- **spacecurve** - Space-filling curve generation algorithms
- **anyhow** - Error handling
- **egui / eframe** - GUI framework
- **egui_commonmark** - Markdown rendering for egui

### Web-specific Dependencies
- **wasm-bindgen** - Rust/JavaScript interop
- **console_error_panic_hook** - Better error reporting in browsers

## Project Structure

```
crates/scurve-gui/
├── src/
│   ├── lib.rs           # Library exports
│   └── web.rs           # Web-only binary (GUI only)
├── assets/              # Web assets
│   └── index.html       # Web page template
├── index.html           # Symlink to assets/index.html
├── tests/               # Integration tests (including wasm build coverage)
│   └── web_build.rs
├── README.md            # This file
```

## Build Targets

The crate supports multiple build targets:

- **Native executable**: `scurve` - Full CLI with GUI support
- **Web application**: `scurve-web` - GUI-only for browser deployment
- **Library**: Available as both cdylib and rlib for integration

## Requirements

### Native
- Rust toolchain
- Graphics drivers supporting OpenGL

### Web
- Rust toolchain with `wasm32-unknown-unknown` target
- wasm-server-runner for development (installed by `cargo xtask web setup`)
- Re-run `cargo xtask web setup` to keep the dependencies, CLI, and runner's
  embedded bindgen support current together
- Modern web browser with WebGL2 support

## Browser Compatibility

Tested and working on:
- Chrome 80+
- Firefox 79+
- Safari 14+
- Edge 80+

Requires WebGL2 support (available in all modern browsers).
