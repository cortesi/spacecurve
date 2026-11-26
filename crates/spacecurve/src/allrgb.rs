//! Complete RGB images, by random access or in traversal order.
//!
//! A pixel's position in the planar traversal selects the same position in
//! the RGB traversal. Incompatible native grids use uniformly embedded cells,
//! ordered by native curve rank. [`AllRgbSampler`] answers single pixels
//! without constructing the complete ordering. [`AllRgbImage`] sorts each
//! ordering once and walks every pixel faster.

use crate::{
    DefaultCoord, DefaultCurve, DefaultIndex, DefaultPoint, curve_from_name,
    error::{Error, Result},
    registry,
};

/// Side length of a complete 24-bit RGB image.
pub const ALL_RGB_SIDE: u32 = 4096;

/// An exact sampler for a 4096 × 4096 image containing every RGB color once.
///
/// Construction does not enumerate the image. Ternary grids retain bounded,
/// lazily populated caches of subtree populations to accelerate nearby queries.
pub struct AllRgbSampler {
    /// Pixel coordinates ordered by the planar curve.
    pattern: GridOrder,
    /// RGB coordinates ordered by the color curve.
    colormap: GridOrder,
}

impl AllRgbSampler {
    /// Construct the pixel and RGB traversals from registry curve names.
    ///
    /// Unknown curves and unsupported dimensions remain errors.
    pub fn new(pattern: &str, colormap: &str) -> Result<Self> {
        Self::at_color_side(pattern, colormap, 256)
    }

    /// Return the exact RGB color at a full-resolution image coordinate.
    ///
    /// Returns a size error when either coordinate is outside the image.
    pub fn color_at(&mut self, x: u32, y: u32) -> Result<[u8; 3]> {
        let side = self.pattern.side;
        if x >= side || y >= side {
            return Err(Error::Size(format!(
                "pixel ({x}, {y}) is outside the {side}×{side} image"
            )));
        }
        let rank = self
            .pattern
            .rank(&DefaultPoint::new(smallvec::smallvec![x, y]));
        let color = self.colormap.point(rank);
        Ok([color[0] as u8, color[1] as u8, color[2] as u8])
    }

    /// Construct an equal-cardinality pixel square and RGB cube with
    /// `color_side` values per channel. Tests use smaller cubes than the full
    /// 256.
    fn at_color_side(pattern: &str, colormap: &str, color_side: u32) -> Result<Self> {
        let shape = ImageShape::new(pattern, colormap, color_side)?;
        Ok(Self {
            pattern: GridOrder::new(pattern, 2, shape.side, shape.pixel_native)?,
            colormap: GridOrder::new(colormap, 3, color_side, shape.color_native)?,
        })
    }
}

/// Every pixel of a 4096 × 4096 image containing every RGB color once, in
/// traversal order, with the same colors as [`AllRgbSampler`].
///
/// Construction sorts the embedded cells of each sampled ordering once, which
/// holds up to 16 Mi ranks in memory. Walking every rank then costs one curve
/// lookup per pixel for a native grid and none for a sampled one.
pub struct AllRgbImage {
    /// Pixel cells ordered by the planar curve.
    pattern: SortedOrder,
    /// RGB cells ordered by the color curve.
    colormap: SortedOrder,
}

impl AllRgbImage {
    /// Construct the pixel and RGB orderings from registry curve names.
    ///
    /// Unknown curves and unsupported dimensions remain errors.
    pub fn new(pattern: &str, colormap: &str) -> Result<Self> {
        Self::at_color_side(pattern, colormap, 256)
    }

    /// Construct an equal-cardinality pixel square and RGB cube with
    /// `color_side` values per channel. Tests use smaller cubes than the full
    /// 256.
    fn at_color_side(pattern: &str, colormap: &str, color_side: u32) -> Result<Self> {
        let shape = ImageShape::new(pattern, colormap, color_side)?;
        Ok(Self {
            pattern: SortedOrder::new(pattern, 2, shape.side, shape.pixel_native)?,
            colormap: SortedOrder::new(colormap, 3, color_side, shape.color_native)?,
        })
    }

    /// Pixel side length of the image.
    pub fn side(&self) -> u32 {
        self.pattern.side
    }

    /// Number of pixels, which equals the number of colors.
    pub fn pixel_count(&self) -> u64 {
        u64::from(self.pattern.side).pow(2)
    }

    /// Pixel coordinates and RGB color at a rank below [`Self::pixel_count`].
    pub fn pixel(&self, rank: u64) -> ([u32; 2], [u8; 3]) {
        let side = self.pattern.side;
        let cell = self.pattern.cell(rank);
        let channel = self.colormap.side;
        let color = self.colormap.cell(rank);
        (
            [cell % side, cell / side],
            [
                (color % channel) as u8,
                (color / channel % channel) as u8,
                (color / channel / channel) as u8,
            ],
        )
    }
}

/// Validated sizes of a pixel square and RGB cube with equal cell counts.
struct ImageShape {
    /// Pixel side length of the image.
    side: u32,
    /// Side of the planar curve grid that embeds the pixels.
    pixel_native: u32,
    /// Side of the color curve grid that embeds the RGB cube.
    color_native: u32,
}

impl ImageShape {
    /// Validate both curves for `color_side` values per channel before either
    /// ordering is constructed.
    fn new(pattern: &str, colormap: &str, color_side: u32) -> Result<Self> {
        if !(1..=256).contains(&color_side) {
            return Err(Error::Size("RGB side must be in 1..=256".into()));
        }
        let count = u64::from(color_side).pow(3);
        let side = count.isqrt() as u32;
        if u64::from(side).pow(2) != count {
            return Err(Error::Size(
                "RGB color count must fill a square image".into(),
            ));
        }
        Ok(Self {
            side,
            pixel_native: registry::next_valid_size::<DefaultCoord, DefaultIndex>(
                pattern, 2, side,
            )?,
            color_native: registry::next_valid_size::<DefaultCoord, DefaultIndex>(
                colormap, 3, color_side,
            )?,
        })
    }
}

/// Round a coordinate on a `side`-wide grid to the uniform, endpoint-preserving
/// sample on a `native_side`-wide grid.
fn embed(coordinate: u32, side: u32, native_side: u32) -> u32 {
    let denominator = u64::from(side - 1);
    ((u64::from(coordinate) * u64::from(native_side - 1) + denominator / 2) / denominator) as u32
}

/// Bits needed to identify any pixel or color in the full image.
const CELL_BITS: u32 = 24;
/// Mask for the requested cell address in a packed rank-and-cell key.
const CELL_MASK: u64 = (1 << CELL_BITS) - 1;

/// A native traversal, or embedded cells sorted once by native rank.
struct SortedOrder {
    /// Curve whose ranks determine the ordering.
    curve: Box<DefaultCurve>,
    /// Side length of the requested pixel or color grid.
    side: u32,
    /// Native rank in the high bits and requested cell address in the low bits.
    samples: Option<Vec<u64>>,
}

impl SortedOrder {
    /// Construct `name` on its native grid and sort the embedded cells when
    /// that grid is larger than `side`.
    fn new(name: &str, dimension: u32, side: u32, native_side: u32) -> Result<Self> {
        let curve = curve_from_name(name, dimension, native_side)?;
        if native_side == side {
            return Ok(Self {
                curve,
                side,
                samples: None,
            });
        }
        let count = u64::from(side).pow(dimension);
        if count > 1 << CELL_BITS || curve.length() - 1 > u64::MAX >> CELL_BITS {
            return Err(Error::Size(
                "sampled RGB grid exceeds packed rank capacity".into(),
            ));
        }
        let mut point = DefaultPoint::new(vec![0; dimension as usize]);
        let mut samples = Vec::with_capacity(count as usize);
        for cell in 0..count {
            let mut remaining = cell;
            for coordinate in &mut point.0 {
                let value = (remaining % u64::from(side)) as u32;
                remaining /= u64::from(side);
                *coordinate = embed(value, side, native_side);
            }
            samples.push((curve.index(&point) << CELL_BITS) | cell);
        }
        samples.sort_unstable();
        Ok(Self {
            curve,
            side,
            samples: Some(samples),
        })
    }

    /// Row-major cell address at `rank`, with the first axis varying fastest.
    fn cell(&self, rank: u64) -> u32 {
        match &self.samples {
            Some(samples) => (samples[rank as usize] & CELL_MASK) as u32,
            None => self
                .curve
                .point(rank)
                .iter()
                .rev()
                .fold(0, |cell, &coordinate| cell * self.side + coordinate),
        }
    }
}

/// A native traversal or uniformly embedded cells ordered by native ranks.
struct GridOrder {
    /// Native curve defining the traversal.
    curve: Box<DefaultCurve>,
    /// Requested side length before embedding.
    side: u32,
    /// Subtree populations when the native grid is larger than requested.
    sampled: Option<EmbeddedOrder>,
}

impl GridOrder {
    /// Construct a native grid and its optional ternary embedding.
    fn new(name: &str, dimension: u32, side: u32, native_side: u32) -> Result<Self> {
        let curve = curve_from_name(name, dimension, native_side)?;
        let sampled = if native_side == side {
            None
        } else {
            // These implementations recursively visit aligned ternary cubes
            // in contiguous rank intervals. A registry size radix alone does
            // not establish that invariant for a future curve implementation.
            if !matches!(name, "loom" | "meurthe" | "peano" | "coil" | "half-coil") {
                return Err(Error::Unsupported(format!(
                    "sampled AllRGB ordering is unsupported for {name}"
                )));
            }
            Some(EmbeddedOrder::new(side, native_side, dimension))
        };
        Ok(Self {
            curve,
            side,
            sampled,
        })
    }

    /// Count requested cells preceding a requested point's native rank.
    fn rank(&mut self, point: &DefaultPoint) -> u64 {
        let Some(sampled) = &mut self.sampled else {
            return self.curve.index(point);
        };
        let mut native = point.clone();
        for coordinate in &mut native.0 {
            *coordinate = sampled.embed(*coordinate);
        }
        let native_rank = self.curve.index(&native);
        let mut start = 0;
        let mut span = self.curve.length();
        let mut side = sampled.native_side;
        let mut rank = 0;
        while side > 1 {
            let child_span = span / sampled.radix as u64;
            let child = ((native_rank - start) / child_span) as usize;
            rank += sampled.children(self.curve.as_ref(), start, span, side)[child];
            start += child as u64 * child_span;
            span = child_span;
            side /= 3;
        }
        rank
    }

    /// Select the requested point at a rank in the sampled traversal.
    fn point(&mut self, mut rank: u64) -> DefaultPoint {
        let Some(sampled) = &mut self.sampled else {
            return self.curve.point(rank);
        };
        let mut start = 0;
        let mut span = self.curve.length();
        let mut side = sampled.native_side;
        while side > 1 {
            let radix = sampled.radix;
            let prefix = sampled.children(self.curve.as_ref(), start, span, side);
            let child = prefix[1..=radix].partition_point(|&count| count <= rank);
            rank -= prefix[child];
            span /= radix as u64;
            start += child as u64 * span;
            side /= 3;
        }
        let mut point = self.curve.point(start);
        for coordinate in &mut point.0 {
            *coordinate = sampled.axis_prefix[*coordinate as usize];
        }
        point
    }
}

/// Maximum cached nodes per traversal, independent of the image's cell count.
const CACHE_NODES: usize = 4096;
/// Maximum children in an RGB traversal's ternary subdivision.
const MAX_CHILDREN: usize = 27;

/// Uniform embedding and bounded subtree-population cache for a ternary grid.
struct EmbeddedOrder {
    /// Number of requested coordinates along each axis.
    side: u32,
    /// Number of native coordinates along each axis.
    native_side: u32,
    /// Number of children per recursive cube.
    radix: usize,
    /// Number of embedded coordinates strictly below each native coordinate.
    axis_prefix: Vec<u32>,
    /// Directly replaced entries avoid unbounded growth and eviction metadata.
    cache: Vec<Option<ChildCounts>>,
}

/// Requested-cell prefix counts for the children of one native subtree.
#[derive(Clone)]
struct ChildCounts {
    /// First native rank in the subtree.
    start: u64,
    /// Number of native ranks in the subtree.
    span: u64,
    /// Number of requested cells before each child, including the final total.
    prefix: [u64; MAX_CHILDREN + 1],
}

impl EmbeddedOrder {
    /// Count one-dimensional samples and allocate a fixed-size empty cache.
    fn new(side: u32, native_side: u32, dimension: u32) -> Self {
        let mut result = Self {
            side,
            native_side,
            radix: 3usize.pow(dimension),
            axis_prefix: vec![0; native_side as usize + 1],
            cache: vec![None; CACHE_NODES],
        };
        for coordinate in 0..side {
            let native = result.embed(coordinate);
            result.axis_prefix[native as usize + 1] += 1;
        }
        for coordinate in 1..result.axis_prefix.len() {
            result.axis_prefix[coordinate] += result.axis_prefix[coordinate - 1];
        }
        result
    }

    /// Round a requested coordinate to the uniform endpoint-preserving sample.
    fn embed(&self, coordinate: u32) -> u32 {
        embed(coordinate, self.side, self.native_side)
    }

    /// Return exact child prefix populations, populating a bounded cache slot.
    fn children(
        &mut self,
        curve: &DefaultCurve,
        start: u64,
        span: u64,
        side: u32,
    ) -> &[u64; MAX_CHILDREN + 1] {
        // Each (start/span, subdivision level) pair identifies one tree node.
        let key = (start / span) * 16 + u64::from(side.ilog(3));
        let slot = (key.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 32) as usize % CACHE_NODES;
        if !self.cache[slot]
            .as_ref()
            .is_some_and(|node| node.start == start && node.span == span)
        {
            let child_span = span / self.radix as u64;
            let child_side = side / 3;
            let dimension = curve.dimensions() as usize;
            let first = curve.point(start);
            let mut axes = [0; 3];
            let mut used = [false; 3];
            let mut trit_place = 1;
            // All five supported families share reflected ternary Gray-code
            // child order. Their frames differ only in axis permutation and
            // reflection. A unit raw trit moves its own axis one cube and
            // each faster axis zero or two cubes, identifying the local frame
            // with dimension lookups instead of 3^dimension lookups.
            for axis in axes.iter_mut().take(dimension - 1) {
                let next = curve.point(start + trit_place * child_span);
                *axis = (0..dimension)
                    .find(|&coordinate| {
                        (first[coordinate] / child_side).abs_diff(next[coordinate] / child_side)
                            == 1
                    })
                    .expect("unit child trit identifies one physical axis");
                used[*axis] = true;
                trit_place *= 3;
            }
            axes[dimension - 1] = (0..dimension)
                .find(|&axis| !used[axis])
                .expect("one physical axis remains");
            let mut populations = [[0; 3]; 3];
            for coordinate in 0..dimension {
                let first_cube = first[coordinate] / child_side;
                let low = first_cube / 3 * side;
                for (digit, population) in populations[coordinate].iter_mut().enumerate() {
                    let physical = if first_cube.is_multiple_of(3) {
                        digit
                    } else {
                        2 - digit
                    };
                    let origin = low + physical as u32 * child_side;
                    *population = u64::from(
                        self.axis_prefix[(origin + child_side) as usize]
                            - self.axis_prefix[origin as usize],
                    );
                }
            }
            let mut prefix = [0; MAX_CHILDREN + 1];
            for child in 0..self.radix {
                let mut raw = child;
                let mut digits = [0; 3];
                for digit in digits.iter_mut().take(dimension) {
                    *digit = raw % 3;
                    raw /= 3;
                }
                let mut odd = false;
                let mut count = 1;
                for local_axis in (0..dimension).rev() {
                    let digit = digits[local_axis];
                    count *= populations[axes[local_axis]][if odd { 2 - digit } else { digit }];
                    odd ^= digit == 1;
                }
                prefix[child + 1] = prefix[child] + count;
            }
            self.cache[slot] = Some(ChildCounts {
                start,
                span,
                prefix,
            });
        }
        &self.cache[slot]
            .as_ref()
            .expect("populated child count cache")
            .prefix
    }
}

#[cfg(test)]
/// Independent ordering oracles and complete-image correctness checks.
mod tests {
    use super::*;

    /// Recursive families covered by the sampled traversal implementation.
    const TERNARY: [&str; 5] = ["loom", "meurthe", "peano", "coil", "half-coil"];

    /// Enumerate requested cells and sort native ranks, independently of
    /// both engines.
    fn sorted_cells(name: &str, dimension: u32, side: u32, native_side: u32) -> Vec<DefaultPoint> {
        let curve = curve_from_name(name, dimension, native_side).unwrap();
        let mut cells = (0..side.pow(dimension))
            .map(|mut cell| {
                let mut requested = Vec::new();
                let mut native = Vec::new();
                for _ in 0..dimension {
                    let coordinate = cell % side;
                    cell /= side;
                    requested.push(coordinate);
                    native.push(if side == 1 {
                        0
                    } else {
                        ((u64::from(coordinate) * u64::from(native_side - 1)
                            + u64::from(side - 1) / 2)
                            / u64::from(side - 1)) as u32
                    });
                }
                (
                    curve.index(&DefaultPoint::new(native)),
                    DefaultPoint::new(requested),
                )
            })
            .collect::<Vec<_>>();
        cells.sort_unstable_by_key(|(rank, _)| *rank);
        cells.into_iter().map(|(_, point)| point).collect()
    }

    /// Compare every rank and point against independently sorted small grids.
    #[test]
    fn embedded_rank_and_select_match_sorted_native_ranks() {
        for name in TERNARY {
            for dimension in [2, 3] {
                for (side, native_side) in [(2, 3), (4, 9), (8, 9), (10, 27), (16, 27)] {
                    let expected = sorted_cells(name, dimension, side, native_side);
                    let mut order = GridOrder::new(name, dimension, side, native_side).unwrap();
                    for (rank, point) in expected.iter().enumerate() {
                        assert_eq!(
                            order.rank(point),
                            rank as u64,
                            "{name} {dimension}D side {side} point {point:?}"
                        );
                        assert_eq!(
                            &order.point(rank as u64),
                            point,
                            "{name} {dimension}D side {side} rank {rank}"
                        );
                    }
                    // Reverse traversal also exercises cache replacement.
                    for (rank, point) in expected.iter().enumerate().rev() {
                        assert_eq!(&order.point(rank as u64), point);
                    }
                }
            }
        }
    }

    /// Check cross-family images against the sorted oracle and color
    /// uniqueness.
    #[test]
    fn complete_small_images_match_sorted_reference_and_are_permutations() {
        for pattern in TERNARY.into_iter().chain(["hilbert"]) {
            for colormap in TERNARY.into_iter().chain(["hilbert"]) {
                let color_side = 4;
                let side = 8;
                let native_pixels =
                    registry::next_valid_size::<u32, u64>(pattern, 2, side).unwrap();
                let native_colors =
                    registry::next_valid_size::<u32, u64>(colormap, 3, color_side).unwrap();
                let pixels = sorted_cells(pattern, 2, side, native_pixels);
                let colors = sorted_cells(colormap, 3, color_side, native_colors);
                let mut sampler =
                    AllRgbSampler::at_color_side(pattern, colormap, color_side).unwrap();
                let image = AllRgbImage::at_color_side(pattern, colormap, color_side).unwrap();
                assert_eq!(image.side(), side);
                assert_eq!(image.pixel_count(), 64);
                let mut seen = [false; 64];
                for (rank, (point, expected)) in pixels.iter().zip(colors).enumerate() {
                    let color = sampler.color_at(point[0], point[1]).unwrap();
                    assert_eq!(
                        color,
                        [expected[0] as u8, expected[1] as u8, expected[2] as u8]
                    );
                    assert_eq!(image.pixel(rank as u64), ([point[0], point[1]], color));
                    let cell = usize::from(color[0])
                        + 4 * usize::from(color[1])
                        + 16 * usize::from(color[2]);
                    assert!(!seen[cell], "duplicate color for {pattern}/{colormap}");
                    seen[cell] = true;
                }
                assert!(seen.into_iter().all(|present| present));
            }
        }
    }

    /// Check every native family against direct planar and RGB curve lookups.
    #[test]
    fn native_sampling_matches_direct_curve_mapping() {
        for name in registry::curve_names(true) {
            let color_side: u32 = if TERNARY.contains(&name) { 9 } else { 4 };
            let side = u32::isqrt(color_side.pow(3));
            let pixels = curve_from_name(name, 2, side).unwrap();
            let colors = curve_from_name(name, 3, color_side).unwrap();
            let mut sampler = AllRgbSampler::at_color_side(name, name, color_side).unwrap();
            let image = AllRgbImage::at_color_side(name, name, color_side).unwrap();
            for rank in 0..colors.length() {
                let point = pixels.point(rank);
                let expected = colors.point(rank);
                let rgb = [expected[0] as u8, expected[1] as u8, expected[2] as u8];
                assert_eq!(
                    sampler.color_at(point[0], point[1]).unwrap(),
                    rgb,
                    "{name} rank {rank}"
                );
                assert_eq!(image.pixel(rank), ([point[0], point[1]], rgb), "{name}");
            }
        }
        assert!(AllRgbSampler::new("moore", "hilbert").is_ok());
        assert!(AllRgbSampler::new("moore", "moore").is_ok());
        assert!(AllRgbSampler::new("unknown", "hilbert").is_err());
        assert!(AllRgbImage::new("unknown", "hilbert").is_err());
    }

    /// Sorted embedded cells follow increasing native ranks from the first
    /// native cell to the last.
    #[test]
    fn sorted_order_follows_uniform_native_ranks() {
        let order = SortedOrder::new("loom", 3, 4, 9).unwrap();
        let native = curve_from_name("loom", 3, 9).unwrap();
        let coordinates = [0, 3, 5, 8];
        let ranks: Vec<_> = (0..64)
            .map(|rank| {
                let cell = order.cell(rank) as usize;
                native.index(&DefaultPoint::new(vec![
                    coordinates[cell % 4],
                    coordinates[cell / 4 % 4],
                    coordinates[cell / 16],
                ]))
            })
            .collect();
        assert_eq!(ranks.first(), Some(&0));
        assert_eq!(ranks.last(), Some(&(native.length() - 1)));
        assert!(ranks.windows(2).all(|pair| pair[0] < pair[1]));
    }

    /// Report pixels outside the image as errors instead of panicking.
    #[test]
    fn out_of_bounds_pixels_are_errors() {
        let mut sampler = AllRgbSampler::new("hilbert", "hilbert").unwrap();
        assert!(sampler.color_at(ALL_RGB_SIDE - 1, ALL_RGB_SIDE - 1).is_ok());
        assert!(matches!(
            sampler.color_at(ALL_RGB_SIDE, 0),
            Err(Error::Size(_))
        ));
        assert!(sampler.color_at(0, ALL_RGB_SIDE).is_err());
    }

    /// Check full-resolution binary queries without sampled-grid machinery.
    #[test]
    fn full_scale_native_queries_match_direct_rank_mapping() {
        let mut sampler = AllRgbSampler::new("hilbert", "zorder").unwrap();
        let pixels = curve_from_name("hilbert", 2, ALL_RGB_SIDE).unwrap();
        let colors = curve_from_name("zorder", 3, 256).unwrap();
        for (x, y) in [
            (0, 0),
            (4095, 4095),
            (0, 4095),
            (4095, 0),
            (17, 2819),
            (2048, 2048),
        ] {
            let expected = colors.point(pixels.index(&DefaultPoint::new(vec![x, y])));
            assert_eq!(
                sampler.color_at(x, y).unwrap(),
                [expected[0] as u8, expected[1] as u8, expected[2] as u8]
            );
        }
    }

    /// Independently split the same 24-bit Morton rank into two pixel axes
    /// and three color channels, without using any curve implementation.
    #[test]
    fn zorder_maps_the_same_rank_from_the_rgb_cube_to_the_image() {
        let mut sampler = AllRgbSampler::new("zorder", "zorder").unwrap();
        let ranks = [0, 0xff_ffff, 0x12_3456, 0xab_cdef, 0xaa_aaaa, 0x55_5555]
            .into_iter()
            .chain((0..24).flat_map(|bit| [1 << bit, 0xff_ffff ^ (1 << bit)]));
        for rank in ranks {
            let mut pixel = [0; 2];
            let mut rgb = [0; 3];
            for bit in 0..24 {
                let digit = (rank >> bit) & 1;
                pixel[bit % 2] |= digit << (bit / 2);
                rgb[bit % 3] |= (digit as u8) << (bit / 3);
            }
            assert_eq!(
                sampler.color_at(pixel[0], pixel[1]).unwrap(),
                rgb,
                "rank {rank}"
            );
        }
    }

    /// Check sampled full-resolution coordinates against the existing PNG
    /// oracle.
    #[test]
    fn full_scale_loom_matches_existing_cli_image() {
        // Captured from docs/loom/allrgb.png, rendered by the CLI's exhaustive
        // native-rank sort. Keep this oracle independent of subtree counting.
        let mut sampler = AllRgbSampler::new("loom", "loom").unwrap();
        for ((x, y), expected) in [
            ((0, 0), [0, 0, 0]),
            ((4095, 4095), [255, 255, 255]),
            ((0, 4095), [62, 24, 209]),
            ((4095, 0), [197, 238, 33]),
            ((17, 2819), [7, 10, 151]),
            ((2048, 2048), [127, 128, 127]),
            ((1024, 3072), [190, 53, 198]),
            ((2184, 2184), [119, 103, 94]),
            ((2730, 1365), [75, 168, 91]),
        ] {
            assert_eq!(sampler.color_at(x, y).unwrap(), expected, "pixel {x},{y}");
        }
    }

    /// Count child populations using a separate native lookup for each child.
    fn enumerated_children(
        order: &GridOrder,
        start: u64,
        span: u64,
        side: u32,
    ) -> [u64; MAX_CHILDREN + 1] {
        let sampled = order.sampled.as_ref().unwrap();
        let child_span = span / sampled.radix as u64;
        let child_side = side / 3;
        let mut prefix = [0; MAX_CHILDREN + 1];
        for child in 0..sampled.radix {
            // Original algorithm: independently ask the native curve for
            // every child, without recovering its frame or using the cache.
            let point = order.curve.point(start + child as u64 * child_span);
            let count = point
                .iter()
                .map(|&coordinate| {
                    let low = coordinate / child_side * child_side;
                    u64::from(
                        sampled.axis_prefix[(low + child_side) as usize]
                            - sampled.axis_prefix[low as usize],
                    )
                })
                .product::<u64>();
            prefix[child + 1] = prefix[child] + count;
        }
        prefix
    }

    /// Compute a sampled rank through uncached native child enumeration.
    fn enumerated_rank(order: &GridOrder, point: &DefaultPoint) -> u64 {
        let sampled = order.sampled.as_ref().unwrap();
        let native = DefaultPoint::new(
            point
                .iter()
                .map(|&coordinate| sampled.embed(coordinate))
                .collect::<Vec<_>>(),
        );
        let native_rank = order.curve.index(&native);
        let mut start = 0;
        let mut span = order.curve.length();
        let mut side = sampled.native_side;
        let mut rank = 0;
        while side > 1 {
            let child_span = span / sampled.radix as u64;
            let child = ((native_rank - start) / child_span) as usize;
            rank += enumerated_children(order, start, span, side)[child];
            start += child as u64 * child_span;
            span = child_span;
            side /= 3;
        }
        rank
    }

    /// Select a sampled point through uncached native child enumeration.
    fn enumerated_point(order: &GridOrder, mut rank: u64) -> DefaultPoint {
        let sampled = order.sampled.as_ref().unwrap();
        let mut start = 0;
        let mut span = order.curve.length();
        let mut side = sampled.native_side;
        while side > 1 {
            let prefix = enumerated_children(order, start, span, side);
            let child = prefix[1..=sampled.radix].partition_point(|&count| count <= rank);
            rank -= prefix[child];
            span /= sampled.radix as u64;
            start += child as u64 * span;
            side /= 3;
        }
        let mut point = order.curve.point(start);
        for coordinate in &mut point.0 {
            *coordinate = sampled.axis_prefix[*coordinate as usize];
        }
        point
    }

    /// Compare recovered frames against native enumeration throughout full
    /// grids.
    #[test]
    fn full_scale_frames_match_uncached_child_enumeration() {
        for name in TERNARY {
            let mut sampler = AllRgbSampler::new(name, name).unwrap();
            let mut random = 0x3154_18a9u32;
            for _ in 0..64 {
                random = random.wrapping_mul(1664525).wrapping_add(1013904223);
                let x = random >> 20;
                random = random.wrapping_mul(1664525).wrapping_add(1013904223);
                let y = random >> 20;
                let pixel = DefaultPoint::new(vec![x, y]);
                let rank = enumerated_rank(&sampler.pattern, &pixel);
                assert_eq!(sampler.pattern.rank(&pixel), rank, "{name} {x},{y}");
                let color = enumerated_point(&sampler.colormap, rank);
                assert_eq!(
                    sampler.color_at(x, y).unwrap(),
                    [color[0] as u8, color[1] as u8, color[2] as u8],
                    "{name} {x},{y}"
                );
            }
        }
    }
}
