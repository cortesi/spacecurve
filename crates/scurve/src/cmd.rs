//! Command handlers for the `scurve` CLI.
//!
//! These functions implement the top‑level subcommands and write the resulting
//! images to disk.

use std::{fs::File, ops::Range, path::Path};

use anyhow::{Result, bail};
use gif::{Encoder, Frame, Repeat};
use spacecurve::{DefaultCoord, DefaultIndex, SpaceCurve, curve_from_name, point::Point, registry};

use crate::map::{
    MapPalette, StrokeOptions, draw_chunk_overlay, render_chunk_image, render_map_image,
};

/// Black color for 0x00.
const COLOR_BLACK: image::Rgba<u8> = image::Rgba([0, 0, 0, 0xff]);
/// White color for 0xFF.
const COLOR_WHITE: image::Rgba<u8> = image::Rgba([0xff, 0xff, 0xff, 0xff]);
/// Green color for control characters (low ASCII).
const COLOR_GREEN: image::Rgba<u8> = image::Rgba([0x4d, 0xaf, 0x4a, 0xff]);
/// Blue color for printable characters.
const COLOR_BLUE: image::Rgba<u8> = image::Rgba([0x10, 0x72, 0xb8, 0xff]);
/// Red color for extended/other characters.
const COLOR_RED: image::Rgba<u8> = image::Rgba([0xe4, 0x1a, 0x1c, 0xff]);

/// Map a byte value to a representative RGBA color used by `vis`.
fn byte_to_color(byte: u8) -> image::Rgba<u8> {
    match byte {
        0x00 => COLOR_BLACK,
        0xff => COLOR_WHITE,
        // Low ASCII control chars approx range
        b if b < 31 => COLOR_GREEN,
        // Printable ASCII approx range
        b if (32..127).contains(&b) => COLOR_BLUE,
        // Extended ASCII / unprintable
        _ => COLOR_RED,
    }
}

/// Map a file into memory for read‑only access.
///
/// Safety rationale: the mapping is read‑only and the `File` is not mutated
/// for the lifetime of the returned map.
fn mmap_readonly(file: &File) -> Result<memmap2::Mmap> {
    // SAFETY: We create a read‑only mapping and only access it immutably.
    let map = unsafe { memmap2::MmapOptions::new().map(file)? };
    Ok(map)
}

/// Visualize a file by mapping each byte through a space‑filling curve.
///
/// The returned image is square with the requested `width`.
pub fn vis(input: &Path, width: u32, pattern_name: &str) -> Result<image::RgbaImage> {
    let file = File::open(input)?;
    let mmap = mmap_readonly(&file)?;

    if mmap.is_empty() {
        bail!("input file is empty");
    }

    let pattern = curve_from_name(pattern_name, 2, width)?;

    let mut imgbuf = image::ImageBuffer::new(width, width);

    let plen = pattern.length() as u128;
    let mlen = mmap.len() as u128;
    for i in 0..pattern.length() {
        let p = pattern.point(i);
        // Integer scaling avoids float rounding that could produce idx == mlen.
        let idx = ((i as u128) * mlen / plen) as usize;
        let byte = mmap[idx.min(mmap.len() - 1)];
        imgbuf.put_pixel(p[0], p[1], byte_to_color(byte));
    }
    Ok(imgbuf)
}

/// Result of rendering a map image.
pub struct MapRender {
    /// The rendered image buffer.
    pub image: image::RgbaImage,
    /// Actual curve dimension (side length) used for the grid.
    pub side: u32,
    /// Whether the requested dimension had to be adjusted upward to satisfy
    /// curve constraints.
    pub adjusted: bool,
}

/// Result of rendering a snake animation.
pub struct SnakeRender {
    /// Actual curve dimension (side length) used for the grid.
    pub side: u32,
    /// Whether the requested dimension had to be adjusted upward to satisfy
    /// curve constraints.
    pub adjusted: bool,
}

/// Parameters controlling snake animation rendering.
pub struct SnakeOptions<'a> {
    /// Output image size in pixels.
    pub size: u32,
    /// Requested logical curve dimension (side length).
    pub curve_dimension: u32,
    /// Pattern name for the curve.
    pub pattern_name: &'a str,
    /// Segment range to animate.
    pub chunk: Range<u32>,
    /// Frames per second for the GIF.
    pub fps: u16,
    /// Stroke styling used for the snake overlay.
    pub stroke: StrokeOptions,
    /// Output GIF path.
    pub output: &'a Path,
    /// Optional color for rendering the full curve beneath the snake overlay.
    pub full_curve: Option<image::Rgba<u8>>,
}

/// Find the smallest curve dimension ≥ `requested_side` that satisfies the
/// pattern constraints.
fn resolve_curve_dimension(pattern_name: &str, requested_side: u32) -> Result<(u32, bool)> {
    let side = registry::next_valid_size::<spacecurve::DefaultCoord, DefaultIndex>(
        pattern_name,
        2,
        requested_side,
    )?;
    Ok((side, side != requested_side))
}

/// Require `chunk` to be a non-empty range within a curve of `length` points.
fn check_chunk(
    chunk: &Range<DefaultIndex>,
    length: DefaultIndex,
    pattern_name: &str,
) -> Result<()> {
    if chunk.start >= chunk.end {
        bail!("chunk start must be less than chunk end");
    }
    if chunk.end > length {
        bail!(
            "chunk end {} exceeds curve length {} for pattern '{}'",
            chunk.end,
            length,
            pattern_name
        );
    }
    Ok(())
}

/// Render a map of a curve using a requested grid dimension.
///
/// - `size`: Output image width/height in pixels.
/// - `curve_dimension`: Requested side length for the curve grid (renders
///   `dimension×dimension` points).
/// - `pattern_name`: Curve name.
/// - `chunk`: Optional [start, end) offsets limiting which part of the curve is
///   drawn.
/// - `stroke`: Stroke rendering options.
pub fn map(
    size: u32,
    curve_dimension: u32,
    pattern_name: &str,
    chunk: Option<Range<u32>>,
    stroke: StrokeOptions,
) -> Result<MapRender> {
    if stroke.line_width == 0 {
        bail!("line width must be >= 1");
    }

    let (side, adjusted) = resolve_curve_dimension(pattern_name, curve_dimension)?;
    let pattern = curve_from_name(pattern_name, 2, side)?;
    let length = pattern.length();
    let zero = DefaultIndex::from(0u8);
    let chunk = chunk
        .map(|range| to_index(range.start)..to_index(range.end))
        .unwrap_or(zero..length);

    check_chunk(&chunk, length, pattern_name)?;

    let imgbuf = render_map_image(size, side, chunk, stroke, &*pattern);
    Ok(MapRender {
        image: imgbuf,
        side,
        adjusted,
    })
}

/// Generate an animated snake GIF where a chunk of the curve marches across all
/// offsets.
pub fn snake(options: SnakeOptions<'_>) -> Result<SnakeRender> {
    let SnakeOptions {
        size,
        curve_dimension,
        pattern_name,
        chunk,
        fps,
        stroke,
        output,
        full_curve,
    } = options;

    if stroke.line_width == 0 {
        bail!("line width must be >= 1");
    }

    if size > u16::MAX as u32 {
        bail!("size {} exceeds GIF limits ({}).", size, u16::MAX);
    }

    let (side, adjusted) = resolve_curve_dimension(pattern_name, curve_dimension)?;
    let pattern = curve_from_name(pattern_name, 2, side)?;
    let length = pattern.length();
    let chunk = to_index(chunk.start)..to_index(chunk.end);
    let two = DefaultIndex::from(2u8);

    check_chunk(&chunk, length, pattern_name)?;

    let chunk_len = chunk.end - chunk.start;
    if chunk_len < two {
        bail!("chunk must span at least two points for animation");
    }

    let mut file = File::create(output)?;
    let mut encoder = Encoder::new(&mut file, size as u16, size as u16, &[])?;
    encoder.set_repeat(Repeat::Infinite)?;

    let frame_delay = frame_delay_from_fps(fps);

    let base_frame = full_curve.map(|foreground| {
        let palette = StrokeOptions {
            palette: MapPalette {
                foreground,
                background: stroke.palette.background,
            },
            ..stroke
        };
        render_map_image(
            size,
            side,
            DefaultIndex::from(0u8)..length,
            palette,
            &*pattern,
        )
    });

    for offset in 0..length {
        let start = (chunk.start + offset) % length;
        let mut frame_image = base_frame
            .clone()
            .unwrap_or_else(|| render_chunk_image(size, side, start, chunk_len, stroke, &*pattern));

        if base_frame.is_some() {
            draw_chunk_overlay(
                &mut frame_image,
                size,
                side,
                start,
                chunk_len,
                stroke,
                &*pattern,
            );
        }

        let mut raw = frame_image.into_raw();
        let mut frame = Frame::from_rgba_speed(size as u16, size as u16, &mut raw, 10);
        frame.delay = frame_delay;
        encoder.write_frame(&frame)?;
    }

    Ok(SnakeRender { side, adjusted })
}

/// Convert frames-per-second into a GIF frame delay (hundredths of a second).
fn frame_delay_from_fps(fps: u16) -> u16 {
    // GIF delays are centiseconds; clamp to at least 1cs to avoid zero-delay
    // frames.
    let fps = fps.max(1);
    ((100 + (fps / 2)) / fps).max(1)
}

/// Generate a 4096×4096 image containing every RGB color exactly once.
///
/// The pixels are laid out following `pattern_name`; the colors are chosen by
/// walking `colormap_name` in RGB space. Curves with incompatible grid sizes
/// order uniformly embedded samples by their native ranks. This preserves
/// every pixel and color, but does not guarantee face-adjacent sampled steps.
pub fn allrgb(pattern_name: &str, colormap_name: &str) -> Result<image::RgbaImage> {
    allrgb_at_size(pattern_name, colormap_name, 256)
}

/// Render a smaller complete color cube with the same mapping as full AllRGB.
fn allrgb_at_size(
    pattern_name: &str,
    colormap_name: &str,
    color_side: u32,
) -> Result<image::RgbaImage> {
    if !(1..=256).contains(&color_side) {
        bail!("RGB side must be in 1..=256");
    }
    let count = u64::from(color_side).pow(3);
    let width = count.isqrt() as u32;
    if u64::from(width).pow(2) != count {
        bail!("RGB color count must fill a square image");
    }
    // Validate both shapes before constructing either potentially large order.
    let pixel_side =
        registry::next_valid_size::<DefaultCoord, DefaultIndex>(pattern_name, 2, width)?;
    let rgb_side =
        registry::next_valid_size::<DefaultCoord, DefaultIndex>(colormap_name, 3, color_side)?;
    let pattern = curve_from_name(pattern_name, 2, pixel_side)?;
    let colormap = curve_from_name(colormap_name, 3, rgb_side)?;
    let pattern = RgbGridOrder::new(pattern, width, pixel_side)?;
    let colormap = RgbGridOrder::new(colormap, color_side, rgb_side)?;
    let mut imgbuf: image::RgbaImage = image::ImageBuffer::new(width, width);

    let mut pb = pbr::ProgressBar::new(u64::from(width));
    pb.format("╢▌▌░╟");

    for i in 0..count {
        let pixel = pattern.cell(i);
        let color = colormap.cell(i);
        if i % u64::from(width) == 0 {
            pb.inc();
        }
        imgbuf.put_pixel(
            pixel % width,
            pixel / width,
            image::Rgba([
                (color % color_side) as u8,
                (color / color_side % color_side) as u8,
                (color / color_side.pow(2)) as u8,
                255,
            ]),
        );
    }

    pb.finish();
    Ok(imgbuf)
}

/// Bits needed to identify any pixel or color in the full AllRGB image.
const RGB_CELL_BITS: u32 = 24;
/// Mask for the original cell address in a packed rank-and-cell key.
const RGB_CELL_MASK: u64 = (1 << RGB_CELL_BITS) - 1;

/// A native traversal or rank-sorted samples of a finer native grid.
struct RgbGridOrder {
    /// Curve whose ranks determine the ordering.
    curve: Box<dyn SpaceCurve<Coord = DefaultCoord, Index = DefaultIndex>>,
    /// Side length of the requested pixel or color grid.
    side: u32,
    /// Native rank in the high bits and requested cell address in the low bits.
    samples: Option<Vec<u64>>,
}

impl RgbGridOrder {
    /// Embed requested coordinates uniformly, including both endpoints.
    fn new(
        curve: Box<dyn SpaceCurve<Coord = DefaultCoord, Index = DefaultIndex>>,
        side: u32,
        native_side: u32,
    ) -> Result<Self> {
        let mut order = Self {
            curve,
            side,
            samples: None,
        };
        if native_side == side {
            return Ok(order);
        }
        let count = u64::from(side).pow(order.curve.dimensions());
        if count > 1 << RGB_CELL_BITS || order.curve.length() - 1 > u64::MAX >> RGB_CELL_BITS {
            bail!("sampled RGB grid exceeds packed rank capacity");
        }
        let mut point = Point::new(vec![0; order.curve.dimensions() as usize]);
        let mut samples = Vec::with_capacity(count as usize);
        let denominator = u64::from(side - 1);
        for cell in 0..count {
            let mut remaining = cell;
            for coordinate in &mut point.0 {
                let value = remaining % u64::from(side);
                remaining /= u64::from(side);
                *coordinate =
                    ((value * u64::from(native_side - 1) + denominator / 2) / denominator) as u32;
            }
            let rank = order.curve.index(&point);
            samples.push((rank << RGB_CELL_BITS) | cell);
        }
        samples.sort_unstable();
        order.samples = Some(samples);
        Ok(order)
    }

    /// Return a row-major cell address, with the first axis varying fastest.
    fn cell(&self, rank: u64) -> u32 {
        if let Some(samples) = &self.samples {
            (samples[rank as usize] & RGB_CELL_MASK) as u32
        } else {
            self.curve
                .point(rank)
                .iter()
                .rev()
                .fold(0, |cell, &coordinate| cell * self.side + coordinate)
        }
    }
}

/// Convert a CLI-provided offset into the default index width.
fn to_index(value: u32) -> DefaultIndex {
    DefaultIndex::from(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sampled_allrgb_preserves_every_color() -> Result<()> {
        for (pattern, colormap) in [
            ("loom", "loom"),
            ("loom", "hilbert"),
            ("hilbert", "loom"),
            ("meurthe", "meurthe"),
            ("meurthe", "hilbert"),
            ("hilbert", "meurthe"),
        ] {
            let image = allrgb_at_size(pattern, colormap, 4)?;
            assert_eq!(image.dimensions(), (8, 8));
            let mut seen = [false; 64];
            for pixel in image.pixels() {
                let [red, green, blue, alpha] = pixel.0;
                assert!(red < 4 && green < 4 && blue < 4);
                assert_eq!(alpha, 255);
                let cell = usize::from(red) + 4 * usize::from(green) + 16 * usize::from(blue);
                assert!(!seen[cell], "repeated color in {pattern}/{colormap}");
                seen[cell] = true;
            }
            assert!(seen.into_iter().all(|present| present));
        }
        Ok(())
    }

    #[test]
    fn native_allrgb_matches_direct_curve_mapping() -> Result<()> {
        for (name, side) in [
            ("hilbert", 4),
            ("moore", 4),
            ("moore", 1),
            ("loom", 9),
            ("loom", 1),
            ("meurthe", 9),
            ("meurthe", 1),
        ] {
            let image = allrgb_at_size(name, name, side)?;
            let pixels = curve_from_name(name, 2, image.width())?;
            let colors = curve_from_name(name, 3, side)?;
            for rank in 0..colors.length() {
                let pixel = pixels.point(rank);
                let color = colors.point(rank);
                assert_eq!(
                    image.get_pixel(pixel[0], pixel[1]).0,
                    [color[0] as u8, color[1] as u8, color[2] as u8, 255]
                );
            }
        }
        Ok(())
    }

    #[test]
    fn sampled_color_order_follows_uniform_loom_ranks() -> Result<()> {
        let order = RgbGridOrder::new(curve_from_name("loom", 3, 9)?, 4, 9)?;
        let native = curve_from_name("loom", 3, 9)?;
        let coordinates = [0, 3, 5, 8];
        let ranks: Vec<_> = (0..64)
            .map(|rank| {
                let cell = order.cell(rank) as usize;
                native.index(&Point::new(vec![
                    coordinates[cell % 4],
                    coordinates[cell / 4 % 4],
                    coordinates[cell / 16],
                ]))
            })
            .collect();
        assert_eq!(ranks.first(), Some(&0));
        assert_eq!(ranks.last(), Some(&(native.length() - 1)));
        assert!(ranks.windows(2).all(|pair| pair[0] < pair[1]));
        Ok(())
    }
}
