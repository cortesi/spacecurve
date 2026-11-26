//! Command‑line entry point for the `scurve` tool.
//!
//! Provides subcommands to render curve maps, visualize files, and launch the
//! GUI.

/// Center-out 3D research lab, sparse data visualizations, and measurements.
mod accretion;
/// Offline interactive atlas and reproducible measurements for Loom.
mod atlas;
/// Commands for generating images from inputs and patterns.
mod cmd;
/// Evaluation command handlers.
mod evals;
/// Helpers to render maps and drawing primitives.
mod map;
/// Writers for offline HTML reports and their companion files.
mod report;

use std::{
    ops::Range,
    path::{Path, PathBuf},
    process,
    str::FromStr,
};

use anyhow::Result;
use clap::{Parser, Subcommand};
use colornames::Color;
use image::{Rgba, RgbaImage};
use map::MapPalette;
use spacecurve::registry;

/// Half-open range of curve offsets parsed from `--chunk`.
#[derive(Clone, Copy, Debug)]
struct ChunkOffsets {
    /// Inclusive start offset for rendering.
    start: u32,
    /// Exclusive end offset for rendering.
    end: u32,
}

impl ChunkOffsets {
    /// Convert the offsets into a standard half-open range.
    fn into_range(self) -> Range<u32> {
        self.start..self.end
    }
}

impl FromStr for ChunkOffsets {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let (start, end) = value
            .split_once(':')
            .ok_or_else(|| "chunk must be in START:END form".to_string())?;

        let parse_bound = |label: &str, bound: &str| -> Result<u32, String> {
            bound.trim().parse::<u32>().map_err(|_| {
                format!("invalid {label} offset '{bound}': expected a non-negative integer")
            })
        };

        let start = parse_bound("start", start)?;
        let end = parse_bound("end", end)?;

        if start >= end {
            return Err(format!(
                "chunk start ({start}) must be less than end ({end})"
            ));
        }

        Ok(Self { start, end })
    }
}

/// Validate a curve name against the known set.
fn parse_curve_name(s: &str) -> Result<String, String> {
    if registry::curve_names(true).contains(&s) {
        Ok(s.to_string())
    } else {
        Err(format!(
            "Invalid curve name '{s}'. Valid options: {}",
            curve_list()
        ))
    }
}

/// Comma-separated keys of every registered curve, for help text.
fn curve_list() -> String {
    registry::curve_names(true).join(", ")
}

/// Parse a named or hex color into an `Rgba` value (alpha defaults to 0xff).
///
/// Supports CSS color names via `colornames`, short/long hex (RGB/RRGGBB),
/// and optional alpha (RGBA/RRGGBBAA) with or without a leading `#`.
fn parse_rgba_color(input: &str) -> Result<Rgba<u8>, String> {
    fn parse_hex_rgba(hex: &str) -> Option<Rgba<u8>> {
        let raw = hex.trim_start_matches('#');
        if !raw.as_bytes().iter().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }

        let from_pair =
            |range: Range<usize>| -> Option<u8> { u8::from_str_radix(&raw[range], 16).ok() };
        let from_nibble = |idx: usize| -> Option<u8> {
            u8::from_str_radix(&raw[idx..idx + 1], 16)
                .ok()
                .map(|v| v * 17)
        };

        match raw.len() {
            3 => Some(Rgba([
                from_nibble(0)?,
                from_nibble(1)?,
                from_nibble(2)?,
                0xff,
            ])),
            4 => Some(Rgba([
                from_nibble(0)?,
                from_nibble(1)?,
                from_nibble(2)?,
                from_nibble(3)?,
            ])),
            6 => Some(Rgba([
                from_pair(0..2)?,
                from_pair(2..4)?,
                from_pair(4..6)?,
                0xff,
            ])),
            8 => Some(Rgba([
                from_pair(0..2)?,
                from_pair(2..4)?,
                from_pair(4..6)?,
                from_pair(6..8)?,
            ])),
            _ => None,
        }
    }

    let trimmed = input.trim();
    if let Some(rgba) = parse_hex_rgba(trimmed) {
        return Ok(rgba);
    }

    let color: Color = trimmed.try_into().map_err(|_| {
        format!(
            "invalid color '{input}': use a named color or hex (RGB/RRGGBB with optional alpha, leading '#' optional)"
        )
    })?;
    let (red, green, blue) = color.rgb();
    Ok(Rgba([red, green, blue, 0xff]))
}

#[derive(Parser)]
#[command(name = "scurve")]
#[command(version = env!("CARGO_PKG_VERSION"))]
/// Top‑level CLI options and subcommands.
struct Cli {
    /// Sets the level of verbosity (`-v`, `-vv`, ...).
    #[arg(short, action = clap::ArgAction::Count, help = "Sets the level of verbosity")]
    v: u8,

    /// Command to execute.
    #[command(subcommand)]
    command: Commands,
}

/// Screenshot target for the GUI.
#[derive(Clone, Copy, Debug, clap::ValueEnum)]
enum ScreenshotPane {
    /// The static curve gallery.
    Atlas,
    /// The 2D curve visualization pane.
    #[value(name = "2d")]
    TwoD,
    /// The 3D curve visualization pane.
    #[value(name = "3d")]
    ThreeD,
    /// The About dialog.
    About,
    /// The settings dropdown.
    Settings,
    /// The settings dropdown in the 3D pane (includes rotation speed).
    #[value(name = "settings-3d")]
    Settings3D,
}

#[derive(Subcommand)]
/// Subcommands supported by the `scurve` tool.
enum Commands {
    /// Generate the offline Accretion lab and its JSON/CSV measurements.
    AccretionLab {
        /// HTML output path; also writes metrics.json and metrics.csv beside
        /// it.
        output: PathBuf,
    },
    /// Generate the offline Loom research atlas and its measurement JSON.
    LoomAtlas {
        /// HTML output path; also writes a metrics.json companion.
        output: PathBuf,
    },
    /// Compare Loom, Hilbert, and Meurthe on shapes and connected regions.
    ShapeComparison {
        /// Offline HTML output path; also writes a data.json companion.
        output: PathBuf,
    },
    #[command(about = "Generate a map of a pattern")]
    /// Generate a map of a pattern.
    Map {
        #[arg(short = 's', long = "size", help = "Square image size in pixels")]
        /// Image size in pixels (square output).
        size: Option<u32>,

        #[arg(
            short = 'd',
            long = "dimension",
            value_name = "SIDE",
            help = "Logical curve dimension (renders a SIDE×SIDE grid)"
        )]
        /// Side length of the curve grid (SIDE×SIDE points).
        curve_dimension: Option<u32>,

        #[arg(
            short = 'w',
            long = "line-width",
            value_name = "PIXELS",
            default_value_t = 1,
            value_parser = clap::value_parser!(u32).range(1..),
            help = "Line width in pixels for the curve stroke"
        )]
        /// Stroke width for the rendered curve.
        line_width: u32,

        #[arg(
            long = "fg",
            visible_alias = "foreground",
            value_parser = parse_rgba_color,
            default_value = "#8080ff",
            value_name = "HEX",
            help = "Foreground color (name or hex; RGB/RRGGBB with optional alpha, '#' optional)"
        )]
        /// Stroke color for the curve.
        foreground: Rgba<u8>,

        #[arg(
            long = "bg",
            visible_alias = "background",
            value_parser = parse_rgba_color,
            default_value = "#ffffff",
            value_name = "HEX",
            help = "Background color (name or hex; RGB/RRGGBB with optional alpha, '#' optional)"
        )]
        /// Background color for the map.
        background: Rgba<u8>,

        #[arg(
            long = "long",
            default_value_t = false,
            help = "Include long edges (segments longer than 1 unit)"
        )]
        /// Render long edges between non-adjacent points.
        long_edges: bool,

        #[arg(
            long = "chunk",
            value_name = "START:END",
            help = "Draw only the curve segment from START (inclusive) to END (exclusive)"
        )]
        /// Optional start/end offsets (START:END) for the rendered curve
        /// segment.
        chunk: Option<ChunkOffsets>,

        #[arg(help = &format!("Pattern name (options: {})", curve_list()), value_parser = parse_curve_name)]
        /// Pattern name.
        pattern: String,

        #[arg(help = "Optional output file path; opens a viewer when omitted")]
        /// Optional output file path (launches a viewer when not provided).
        output: Option<PathBuf>,
    },

    #[command(about = "Generate an animated snake GIF for a pattern")]
    /// Generate an animated snake GIF showing a moving curve segment.
    Snake {
        #[arg(short = 's', long = "size", help = "Square image size in pixels")]
        /// Image size in pixels (square output).
        size: Option<u32>,

        #[arg(
            short = 'd',
            long = "dimension",
            value_name = "SIDE",
            help = "Logical curve dimension (renders a SIDE×SIDE grid)"
        )]
        /// Side length of the curve grid (SIDE×SIDE points).
        curve_dimension: Option<u32>,

        #[arg(
            short = 'w',
            long = "line-width",
            value_name = "PIXELS",
            default_value_t = 1,
            value_parser = clap::value_parser!(u32).range(1..),
            help = "Line width in pixels for the curve stroke"
        )]
        /// Stroke width for the rendered curve.
        line_width: u32,

        #[arg(
            long = "fg",
            visible_alias = "foreground",
            value_parser = parse_rgba_color,
            default_value = "#8080ff",
            value_name = "HEX",
            help = "Foreground color (name or hex; RGB/RRGGBB with optional alpha, '#' optional)"
        )]
        /// Stroke color for the curve.
        foreground: Rgba<u8>,

        #[arg(
            long = "bg",
            visible_alias = "background",
            value_parser = parse_rgba_color,
            default_value = "#ffffff",
            value_name = "HEX",
            help = "Background color (name or hex; RGB/RRGGBB with optional alpha, '#' optional)"
        )]
        /// Background color for the map.
        background: Rgba<u8>,

        #[arg(
            long = "full",
            value_name = "COLOR",
            value_parser = parse_rgba_color,
            help = "Draw the full curve in COLOR beneath the animated snake"
        )]
        /// Optional full-curve color to render behind the snake overlay.
        full: Option<Rgba<u8>>,

        #[arg(
            long = "long",
            default_value_t = false,
            help = "Include long edges (segments longer than 1 unit)"
        )]
        /// Render long edges between non-adjacent points.
        long_edges: bool,

        #[arg(
            long = "chunk",
            value_name = "START:END",
            required = true,
            help = "Chunk to animate (START inclusive, END exclusive)"
        )]
        /// Mandatory start/end offsets (START:END) for the animated segment.
        chunk: ChunkOffsets,

        #[arg(
            long = "fps",
            default_value_t = 20,
            value_parser = clap::value_parser!(u16).range(1..=120),
            help = "Frames per second for the animated GIF"
        )]
        /// Frames per second for the animation (1-120).
        fps: u16,

        #[arg(help = &format!("Pattern name (options: {})", curve_list()), value_parser = parse_curve_name)]
        /// Pattern name.
        pattern: String,

        #[arg(help = "Output GIF file path")]
        /// Output GIF path (required).
        output: PathBuf,
    },

    #[command(
        about = "Generate a dense map of a pattern that contains one pixel for each RGB colour"
    )]
    /// Generate a dense map that contains one pixel for each RGB colour.
    Allrgb {
        #[arg(short = 'c', long = "colormap", help = &format!("Pattern name for color map (options: {})", curve_list()), value_parser = parse_curve_name)]
        /// Optional pattern name for the color map (defaults to `pattern`).
        colormap: Option<String>,

        #[arg(help = &format!("Pattern name (options: {})", curve_list()), value_parser = parse_curve_name)]
        /// Pattern name for pixel layout.
        pattern: String,

        #[arg(help = "Optional output file path; opens a viewer when omitted")]
        /// Optional output file path (launches a viewer when not provided).
        output: Option<PathBuf>,
    },

    #[command(about = "visualise a file")]
    /// Visualise a file using a space‑filling curve.
    Vis {
        #[arg(short = 'p', long = "pattern", help = &format!("Pattern name (options: {})", curve_list()), value_parser = parse_curve_name)]
        /// Optional pattern name (defaults to `hilbert`).
        pattern: Option<String>,

        #[arg(
            short = 'w',
            long = "width",
            help = "Image width; rounds up to a side the pattern supports"
        )]
        /// Output image width/height in pixels.
        width: Option<u32>,

        #[arg(help = "File to visualise")]
        /// Input file to visualise.
        input: PathBuf,

        #[arg(help = "Optional output file path; opens a viewer when omitted")]
        /// Optional output file path (launches a viewer when not provided).
        output: Option<PathBuf>,
    },

    #[command(about = "Open GUI window")]
    /// Launch the interactive GUI.
    Gui {
        #[arg(
            long = "dev",
            help = "Show experimental curves (e.g. Hairy Onion) in the GUI"
        )]
        /// Enable experimental curves in the GUI selectors.
        dev: bool,

        #[arg(
            long = "dev-mcp",
            help = "Enable the embedded eguidev runtime for automation"
        )]
        /// Enable the embedded DevMCP runtime for automation.
        dev_mcp: bool,
    },

    #[command(about = "Take a screenshot of the GUI")]
    /// Capture a screenshot of a specific GUI pane.
    Screenshot {
        #[arg(
            short = 'p',
            long = "pane",
            value_enum,
            default_value = "2d",
            help = "Which pane to screenshot"
        )]
        /// Which pane to capture.
        pane: ScreenshotPane,

        #[arg(help = "Output PNG file path")]
        /// Output file path for the screenshot.
        output: PathBuf,
    },

    #[command(
        name = "list-curves",
        about = "List supported curve names and constraints"
    )]
    /// List supported curves and their constraints.
    ListCurves,

    #[command(about = "Evaluate curve locality metrics")]
    /// Evaluate curve locality metrics.
    Evals {
        #[arg(
            long = "curves",
            value_name = "NAMES",
            help = "Comma-separated curve keys (defaults to all supported curves)"
        )]
        /// Optional curve keys to evaluate.
        curves: Option<String>,

        #[arg(
            long = "include-experimental",
            help = "Include experimental curves when using default selection"
        )]
        /// Include experimental curves when selecting all curves.
        include_experimental: bool,

        #[arg(
            long = "json",
            help = "Output results as JSON instead of an ASCII table"
        )]
        /// Emit JSON output.
        json: bool,

        #[arg(
            long = "metrics",
            value_name = "NAMES",
            help = "Comma-separated metric names to display (defaults to all)"
        )]
        /// Optional metric names to display.
        metrics: Option<String>,

        #[arg(long = "seed", default_value_t = 0, help = "RNG seed for sampling")]
        /// RNG seed for reproducible sampling.
        seed: u64,

        #[command(subcommand)]
        /// Evaluation to run.
        command: EvalsCommand,
    },
}

#[derive(Subcommand)]
/// Evaluation subcommands supported by `scurve evals`.
enum EvalsCommand {
    #[command(about = "Nearest-neighbor stretch metrics")]
    /// Nearest-neighbor stretch metrics.
    Nns {
        #[arg(
            long = "size",
            value_name = "N",
            value_parser = clap::value_parser!(u32).range(1..),
            help = "Grid side length (for a size^dimension grid)"
        )]
        /// Grid side length (for a size^dimension grid).
        size: u32,

        #[arg(
            long = "dim",
            value_name = "D",
            default_value_t = 2,
            value_parser = clap::value_parser!(u32).range(1..),
            help = "Number of dimensions"
        )]
        /// Number of dimensions.
        dim: u32,

        #[arg(
            long = "samples",
            value_name = "N",
            value_parser = clap::value_parser!(u32).range(1..),
            help = "Number of points to sample"
        )]
        /// Optional number of points to sample.
        samples: Option<u32>,
    },

    #[command(about = "Windowed locality (WL∞/WL2) profile metrics")]
    /// Windowed locality (WL∞/WL2) profile metrics.
    Wl {
        #[arg(
            long = "size",
            value_name = "N",
            value_parser = clap::value_parser!(u32).range(1..),
            help = "Grid side length (for a size^dimension grid)"
        )]
        /// Grid side length (for a size^dimension grid).
        size: u32,

        #[arg(
            long = "dim",
            value_name = "D",
            default_value_t = 2,
            value_parser = clap::value_parser!(u32).range(1..),
            help = "Number of dimensions"
        )]
        /// Number of dimensions.
        dim: u32,

        #[arg(
            long = "segments",
            value_name = "L1,L2,...",
            help = "Comma-separated segment lengths (defaults to powers of two)"
        )]
        /// Optional comma-separated segment lengths to profile.
        segments: Option<String>,

        #[arg(
            long = "mode",
            value_name = "MODE",
            default_value = "sample",
            help = "Scan mode: exact or sample"
        )]
        /// Scan mode: exact or sample.
        mode: WlScanModeArg,

        #[arg(
            long = "windows-per-len",
            value_name = "N",
            default_value_t = 512,
            value_parser = clap::value_parser!(u32).range(1..),
            help = "Windows to sample per segment length when mode=sample"
        )]
        /// Windows to sample per segment length when mode=sample.
        windows_per_len: u32,
    },

    #[command(about = "Run all evaluations with default settings")]
    /// Run all evaluations with default settings.
    All,

    #[command(about = "List available evaluation metrics")]
    /// List available evaluation metrics.
    List,
}

#[derive(clap::ValueEnum, Clone, Copy, Debug)]
/// Scan mode selection for WL profiles.
enum WlScanModeArg {
    /// Scan every window.
    Exact,
    /// Sample windows uniformly.
    Sample,
}

/// Print a success message, or exit after printing the error and its causes.
fn report_ok(result: Result<()>, ok_msg: &str) {
    match result {
        Ok(()) => println!("{ok_msg}"),
        Err(e) => {
            eprintln!("{e:#}");
            process::exit(1);
        }
    }
}

/// List the files a report wrote, or exit after printing the error.
fn report_written(result: Result<Vec<PathBuf>>) {
    let message = result.as_ref().map_or_else(
        |_| String::new(),
        |paths| {
            let names: Vec<_> = paths
                .iter()
                .map(|path| path.display().to_string())
                .collect();
            format!("Wrote {}", names.join(", "))
        },
    );
    report_ok(result.map(drop), &message);
}

/// Save an image to disk or show it in an egui viewer when no path is given.
fn deliver_image(image: RgbaImage, output: Option<&Path>, window_title: &str) -> Result<()> {
    if let Some(path) = output {
        image.save(path)?;
    } else {
        println!("No output file provided; opening viewer (close the window to finish)...");
        egui_img::view_image(window_title, image)?;
    }

    Ok(())
}

/// Handle the `vis` subcommand.
fn handle_vis(
    input: &Path,
    output: Option<&Path>,
    width: Option<u32>,
    pattern: Option<&str>,
) -> Result<()> {
    let width = width.unwrap_or(256);
    let pattern_name = pattern.unwrap_or("hilbert");
    let image = cmd::vis(input, width, pattern_name)?;
    warn_if_adjusted(width, pattern_name, image.width());
    deliver_image(image, output, &format!("vis: {pattern_name}"))
}

/// Output image size in pixels when `map` or `snake` gets no `--size`.
const DEFAULT_IMAGE_SIZE: u32 = 512;
/// Requested curve side length when `map` or `snake` gets no dimension.
const DEFAULT_CURVE_DIMENSION: u32 = 16;

/// Tell the user when a requested side length was rounded to one that
/// `pattern` supports.
fn warn_if_adjusted(requested: u32, pattern: &str, side: u32) {
    if side != requested {
        eprintln!(
            "Requested side length {requested} is not valid for pattern '{pattern}'; using {side} instead."
        );
    }
}

/// Handle the `map` subcommand.
fn handle_map(
    size: Option<u32>,
    curve_dimension: Option<u32>,
    pattern: &str,
    output: Option<&Path>,
    chunk: Option<ChunkOffsets>,
    stroke: map::StrokeOptions,
) -> Result<()> {
    let requested_dimension = curve_dimension.unwrap_or(DEFAULT_CURVE_DIMENSION);
    let render = cmd::map(
        size.unwrap_or(DEFAULT_IMAGE_SIZE),
        requested_dimension,
        pattern,
        chunk.map(ChunkOffsets::into_range),
        stroke,
    )?;
    warn_if_adjusted(requested_dimension, pattern, render.side);
    deliver_image(render.image, output, &format!("map: {pattern}"))
}

/// Parameters supplied by the CLI for the `snake` subcommand.
#[derive(Clone, Copy)]
struct SnakeInput<'a> {
    /// Requested output size in pixels (`DEFAULT_IMAGE_SIZE` when `None`).
    size: Option<u32>,
    /// Requested curve dimension (`DEFAULT_CURVE_DIMENSION` when `None`).
    curve_dimension: Option<u32>,
    /// Curve pattern name.
    pattern: &'a str,
    /// Offset range for the animated segment.
    chunk: ChunkOffsets,
    /// Destination GIF path.
    output: &'a Path,
    /// Frames per second.
    fps: u16,
    /// Stroke styling options.
    stroke: map::StrokeOptions,
    /// Optional colour for the static full-curve layer.
    full_curve: Option<Rgba<u8>>,
}

/// Handle the `snake` subcommand.
fn handle_snake(input: SnakeInput<'_>) -> Result<()> {
    let SnakeInput {
        size,
        curve_dimension,
        pattern,
        chunk,
        output,
        fps,
        stroke,
        full_curve,
    } = input;

    let requested_dimension = curve_dimension.unwrap_or(DEFAULT_CURVE_DIMENSION);
    let side = cmd::snake(cmd::SnakeOptions {
        size: size.unwrap_or(DEFAULT_IMAGE_SIZE),
        curve_dimension: requested_dimension,
        pattern_name: pattern,
        chunk: chunk.into_range(),
        fps,
        stroke,
        output,
        full_curve,
    })?;
    warn_if_adjusted(requested_dimension, pattern, side);
    Ok(())
}

/// Handle the `allrgb` subcommand.
fn handle_allrgb(pattern: &str, colormap: Option<&str>, output: Option<&Path>) -> Result<()> {
    let colormap = colormap.unwrap_or(pattern);
    let image = cmd::allrgb(pattern, colormap)?;
    deliver_image(image, output, &format!("allrgb: {pattern}/{colormap}"))
}

/// Handle the `gui` subcommand.
fn handle_gui(dev: bool, dev_mcp: bool) {
    report_ok(
        scurve_gui::gui_with_options(scurve_gui::GuiOptions {
            include_experimental_curves: dev,
            show_dev_overlay: dev,
            enable_mcp: dev_mcp,
            ..scurve_gui::GuiOptions::default()
        }),
        "OK!",
    );
}

/// Handle the `screenshot` subcommand.
fn handle_screenshot(pane: ScreenshotPane, output: PathBuf) {
    use scurve_gui::{ScreenshotConfig, ScreenshotTarget};

    let target = match pane {
        ScreenshotPane::Atlas => ScreenshotTarget::Atlas,
        ScreenshotPane::TwoD => ScreenshotTarget::TwoD,
        ScreenshotPane::ThreeD => ScreenshotTarget::ThreeD,
        ScreenshotPane::About => ScreenshotTarget::About,
        ScreenshotPane::Settings => ScreenshotTarget::Settings,
        ScreenshotPane::Settings3D => ScreenshotTarget::Settings3D,
    };

    let config = ScreenshotConfig {
        target,
        output_path: output,
    };

    report_ok(
        scurve_gui::gui_with_screenshot(Some(config)),
        "Screenshot saved!",
    );
}

/// Handle the `list-curves` subcommand.
fn handle_list_curves() {
    println!("Supported curves (key — display — constraints):");
    for key in registry::curve_names(true) {
        let entry = registry::find::<spacecurve::DefaultCoord, spacecurve::DefaultIndex>(key)
            .expect("registry entry");
        println!(
            "- {} — {} — {}",
            entry.key, entry.display, entry.constraints
        );
    }
}

fn main() {
    let cli = Cli::parse();

    match cli.command {
        Commands::AccretionLab { output } => report_written(accretion::write(&output)),
        Commands::LoomAtlas { output } => report_written(atlas::write(&output)),
        Commands::ShapeComparison { output } => report_written(atlas::shapes::write(&output)),
        Commands::Vis {
            input,
            output,
            width,
            pattern,
        } => report_ok(
            handle_vis(&input, output.as_deref(), width, pattern.as_deref()),
            "OK!",
        ),
        Commands::Map {
            pattern,
            size,
            curve_dimension,
            line_width,
            output,
            foreground,
            background,
            chunk,
            long_edges,
        } => report_ok(
            handle_map(
                size,
                curve_dimension,
                &pattern,
                output.as_deref(),
                chunk,
                map::StrokeOptions {
                    line_width,
                    long_edges,
                    palette: MapPalette {
                        foreground,
                        background,
                    },
                },
            ),
            "OK!",
        ),
        Commands::Allrgb {
            pattern,
            colormap,
            output,
        } => report_ok(
            handle_allrgb(&pattern, colormap.as_deref(), output.as_deref()),
            "OK!",
        ),
        Commands::Snake {
            pattern,
            size,
            curve_dimension,
            line_width,
            output,
            foreground,
            background,
            chunk,
            fps,
            long_edges,
            full,
        } => report_ok(
            handle_snake(SnakeInput {
                size,
                curve_dimension,
                pattern: &pattern,
                chunk,
                output: &output,
                fps,
                stroke: map::StrokeOptions {
                    line_width,
                    long_edges,
                    palette: MapPalette {
                        foreground,
                        background,
                    },
                },
                full_curve: full,
            }),
            "Saved snake GIF!",
        ),
        Commands::Gui { dev, dev_mcp } => handle_gui(dev, dev_mcp),
        Commands::Screenshot { pane, output } => handle_screenshot(pane, output),
        Commands::ListCurves => handle_list_curves(),
        Commands::Evals {
            curves,
            include_experimental,
            json,
            metrics,
            seed,
            command,
        } => {
            let options = evals::EvalsCommonOptions {
                curves,
                include_experimental,
                json,
                metrics,
                seed,
            };
            let result = match command {
                EvalsCommand::Nns { size, dim, samples } => {
                    evals::handle_nns(&options, size, dim, samples)
                }
                EvalsCommand::Wl {
                    size,
                    dim,
                    segments,
                    mode,
                    windows_per_len,
                } => evals::handle_wl(
                    &options,
                    size,
                    dim,
                    segments.as_deref(),
                    mode,
                    windows_per_len,
                ),
                EvalsCommand::All => evals::handle_all(&options),
                EvalsCommand::List => evals::handle_list(&options),
            };
            if let Err(err) = result {
                eprintln!("{err:#}");
                process::exit(1);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ChunkOffsets;

    #[test]
    fn parses_chunk_offsets() {
        let chunk: ChunkOffsets = "1:5".parse().unwrap();
        assert_eq!(chunk.into_range(), 1..5);
    }

    #[test]
    fn rejects_invalid_chunks() {
        assert!("5:1".parse::<ChunkOffsets>().is_err());
        assert!("abc".parse::<ChunkOffsets>().is_err());
        assert!("1:".parse::<ChunkOffsets>().is_err());
    }
}
