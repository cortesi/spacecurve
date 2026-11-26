# Scurve

Command-line tool for space-filling curve visualization and binary file analysis.

This is the main CLI application that provides various commands for generating curve visualizations, analyzing binary files, and launching the interactive GUI.

## Features

- **Binary file visualization**: Convert binary data into visual patterns using space-filling curves
- **Pattern generation**: Create maps and visualizations of different curve types
- **AllRGB generation**: Generate dense color maps using all RGB values
- **Curve evaluation**: Compare locality metrics across curve families
- **Interactive GUI**: Launch the GUI interface for real-time exploration
- **Multiple output formats**: Save results as image files or display interactively

## Installation

```bash
cargo install --path .
```

## Usage

### Commands

#### Visualize a Binary File
```bash
scurve vis -p hilbert -w 512 input.bin
```

#### Generate a Curve Pattern Map  
```bash
scurve map -s 512 -w 2 -d 16 hilbert
scurve map -d 27 meurthe meurthe.png
```

Peano, Coil, Half-coil, and Meurthe use side lengths `1, 3, 9, 27, ...`.
Harmonious Hilbert and Moore use powers of two. All appear in the alphabetical
Atlas and both dimensional views. Moore supports every dimension from two upward.
The GUI offers matching sizes for each family.

#### Create AllRGB Visualization
```bash
scurve allrgb -c hilbert zorder
scurve allrgb loom loom-allrgb.png
```

#### Evaluate Curve Locality Metrics
```bash
scurve evals nns --size 64 --dim 2
```

#### Launch Interactive GUI
```bash
scurve gui
```

#### Explore Loom and Dimensional Regridding
```sh
scurve map -d 27 loom loom.png
scurve loom-atlas loom.html
scurve shape-comparison shapes.html
```

`loom-atlas` writes a standalone interactive HTML atlas and `loom.metrics.json`.
It includes linked 3D↔2D and N-D views, reference curves, and exhaustive locality
measurements. Open the HTML directly in a browser. Loom uses powers of three;
`map` rounds up to a supported side and the GUI selects matching sizes.
`allrgb loom` contains all 16,777,216 RGB colors exactly once in a 4096×4096
image. It embeds the pixel and color grids uniformly in Loom's next supported
grids (6561² and 729³), rounds to the nearest coordinates with both endpoints
included, and pairs their sorted ranks. This sampling preserves every color
and pixel; it does not preserve the native curve's face-adjacent steps.

`shape-comparison` writes an offline comparison of Loom, Hilbert, and Meurthe
on identical shapes. It shows linked 3D↔2D views, fragmentation and new-contact
measurements, and a complete suite of fixed placements. Its `.data.json`
companion contains every source mask, permutation, and result. See the
[experiment definitions](../../docs/shape-comparison.md) for sampling policies
and interpretation.

#### Explore Center-Out 3D Data

```sh
scurve accretion-lab accretion/index.html
```

This writes a self-contained Accretion lab and companion `metrics.json` and
`metrics.csv`. Compare growing prefixes, sparse entropy signals, or a local
binary file using linked 3D views. It includes three Accretion profiles,
Hilbert, center-shifted Moore, and shell controls. Geometry uses 16³ and 32³
grids; measurements also cover 64³. See the
[research report](../../docs/accretion.md) for proofs and measured tradeoffs.
Accretion currently has a 3D-only library API and is separate from the standard
2D/3D curve catalogue.

### Options

- `-p, --pattern`: Space-filling curve pattern (hilbert, zorder, etc.)
- `-w, --width` (vis): Output image width/height for `vis`, rounded up to a side the pattern supports
- `-s, --size` (map): Square output size for `map`
- `-w, --line-width` (map): Line width in pixels for `map`
- `-d, --dimension`: Side length of the curve grid (renders `dimension×dimension` points)
- `--fg, --foreground`: Foreground stroke color for `map` (named colours or hex with optional alpha, `#` optional)
- `--bg, --background`: Background color for `map` (named colours or hex with optional alpha, `#` optional)
- `-c, --colormap`: Color mapping pattern for AllRGB
- `--curves` (evals): Comma-separated curve keys to evaluate
- `--metrics` (evals): Comma-separated metric names to display
- `--json` (evals): Emit machine-readable JSON output
- Omit the final `output` path on `map`, `vis`, or `allrgb` to open a native egui preview window

Map and snake dimensions, and `vis` widths, are rounded up to the nearest valid size for the
selected curve (e.g., a Hilbert curve requested with `-d 3` renders using `-d 4` and prints a
warning).

### Available Curve Types

- `hilbert` - Hilbert curve
- `harmonious-hilbert` - Harmonious Hilbert curve
- `moore` - N-dimensional Moore curve with adjacent start and end points
- `peano` - Ternary Peano curve
- `coil` - Ternary Coil curve
- `half-coil` - Ternary Half-coil curve
- `meurthe` - Ternary Meurthe curve
- `loom` - Ternary Loom curve
- `zorder` - Z-order (Morton) curve  
- `scan` - Linear scan
- And more...

## Architecture

This CLI tool uses the `scurve-gui` crate for the interactive GUI functionality and the `spacecurve` crate for curve generation algorithms. The visualization commands use native libraries for image processing and window management.

## Dependencies

- spacecurve — core curve-generation algorithms
- scurve-gui — interactive GUI (built on egui/eframe)
- egui-img — native preview window for rendered images
- anyhow — error handling with context
- clap — command-line argument parsing
- image — image encoding/decoding
- gif — animated GIF encoding for `snake`
- pbr — simple progress bar for long-running ops
- memmap2 — memory-mapped file I/O used by `vis`
- colornames — named colours for `map` and `snake`
- tabled — evaluation tables
- serde, serde_json — JSON output for evaluations and reports
