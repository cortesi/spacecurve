//! Deterministic measurements for finite three-dimensional traversals.

use std::{
    array,
    collections::{BTreeMap, HashMap},
};

use anyhow::{Result, ensure};
use serde::Serialize;

use super::Signal;

/// Number of identically sampled starts for every interval length and split.
pub(super) const INTERVAL_SAMPLES: usize = 256;
/// Seed reserved for exploratory comparisons.
pub(super) const TRAIN_SEED: u64 = 0x5363_7572_7665_0001;
/// Separate seed for reporting comparisons after exploratory choices.
pub(super) const EVAL_SEED: u64 = 0x5363_7572_7665_0002;
/// Entropy threshold defining a visible feature voxel.
pub(super) const THRESHOLD: f64 = 5.5;
/// Fixed interval cardinalities supplemented by grid-relative scales.
const BASE_INTERVAL_LENGTHS: [usize; 5] = [16, 64, 256, 1024, 4096];
/// Consecutive points summarized by one exact cached bounding box.
const BOUNDS_CHUNK_SIZE: usize = 64;

/// A scalar's display metadata and interpretation.
#[derive(Serialize)]
pub(super) struct MetricLabel {
    /// Human-readable metric name.
    label: String,
    /// Unit of the reported value.
    unit: &'static str,
    /// Whether smaller, larger, or neither is preferred.
    direction: &'static str,
    /// Exact finite-grid definition and qualification.
    description: String,
}

/// Measurements and labels collected together to prevent undocumented fields.
pub(super) struct Measurements {
    /// Flat scalar results suitable for JSON and CSV.
    pub(super) values: BTreeMap<String, f64>,
    /// Interpretation of every result field.
    pub(super) labels: BTreeMap<String, MetricLabel>,
}

impl Measurements {
    /// Begin an empty set of documented measurements.
    fn new() -> Self {
        Self {
            values: BTreeMap::new(),
            labels: BTreeMap::new(),
        }
    }

    /// Record one scalar and its display definition.
    fn record(
        &mut self,
        key: &str,
        value: f64,
        label: &str,
        unit: &'static str,
        direction: &'static str,
        description: &str,
    ) {
        self.values.insert(key.into(), value);
        self.labels.insert(
            key.into(),
            MetricLabel {
                label: label.into(),
                unit,
                direction,
                description: description.into(),
            },
        );
    }

    /// Record the mean, nearest-rank p95, and maximum of a sample distribution.
    fn distribution(&mut self, key: &str, values: &mut [f64], label: &str, description: &str) {
        values.sort_unstable_by(f64::total_cmp);
        for (suffix, statistic, value) in [
            (
                "mean",
                "mean",
                values.iter().sum::<f64>() / values.len() as f64,
            ),
            ("p95", "p95", percentile(values, 95)),
            ("max", "maximum", *values.last().unwrap()),
        ] {
            self.record(
                &format!("{key}_{suffix}"),
                value,
                &format!("{label}: {statistic}"),
                "ratio",
                "lower",
                description,
            );
        }
    }
}

/// Measure a finite traversal, using exhaustive grid checks and seeded windows.
pub(super) fn evaluate(points: &[[u32; 3]], side: u32, signals: &[Signal]) -> Result<Measurements> {
    ensure!(side > 1, "study grids require side > 1");
    let count = side.pow(3) as usize;
    ensure!(
        points.len() == count,
        "traversal length differs from grid volume"
    );
    let mut inverse = vec![usize::MAX; count];
    let mut duplicates = 0;
    for (rank, &point) in points.iter().enumerate() {
        ensure!(
            point.iter().all(|&coordinate| coordinate < side),
            "curve point outside study grid"
        );
        let cell = address(point, side);
        if inverse[cell] != usize::MAX {
            duplicates += 1;
        }
        inverse[cell] = rank;
    }
    let unique = count - duplicates;
    let mut result = Measurements::new();
    result.record(
        "coverage",
        unique as f64 / count as f64,
        "Grid coverage",
        "fraction",
        "higher",
        "Number of distinct in-bounds visited voxels divided by side cubed; measured exhaustively.",
    );
    result.record(
        "duplicates",
        duplicates as f64,
        "Repeated voxel visits",
        "count",
        "lower",
        "Repeated addresses in the complete traversal; measured exhaustively.",
    );
    // Later measurements require the permutation established by these checks.
    ensure!(
        duplicates == 0,
        "study metrics require a bijective traversal"
    );
    let mut jumps = 0;
    let mut max_step: f64 = 0.0;
    for pair in points.windows(2) {
        if manhattan(pair[0], pair[1]) != 1 {
            jumps += 1;
        }
        max_step = max_step.max(euclidean(pair[0], pair[1]));
    }
    result.record("step_jumps", jumps as f64, "Non-face-adjacent steps", "count", "lower", "Consecutive rank pairs with Manhattan distance other than one; the closing pair is excluded.");
    result.record(
        "max_step",
        max_step,
        "Largest step",
        "voxels",
        "lower",
        "Largest Euclidean distance between consecutive ranks; the closing pair is excluded.",
    );
    result.record("closed", if manhattan(points[0], points[count - 1]) == 1 { 1.0 } else { 0.0 }, "Face-adjacent closure", "boolean", "neutral", "One when the final and initial voxels share a face; measured for this finite grid, not an infinite-curve proof.");
    result.record(
        "start_radius",
        radius(points[0], side),
        "Starting radius",
        "fraction",
        "lower",
        "L-infinity radius from the geometric grid center, divided by the outermost grid radius.",
    );
    result.record("prefix_radius_excess", prefix_radius_excess(points, side), "Outward prefix excess", "ratio", "lower", "Average over every nonempty rank prefix of (its mean normalized L-infinity radius minus the minimum possible mean for a prefix of the same cardinality). Zero is the ideal radius-sorted order; this depends on order rather than the invariant total radius.");
    let mut gaps = Vec::with_capacity(3 * count);
    for (cell, &rank) in inverse.iter().enumerate() {
        for neighbor in positive_neighbors(cell, side).into_iter().flatten() {
            gaps.push(rank.abs_diff(inverse[neighbor]) as f64 / count as f64);
        }
    }
    result.distribution("neighbor_gap", &mut gaps, "Spatial-neighbor rank gap", "Absolute rank difference divided by grid volume, across every undirected face-neighbor edge exactly once.");
    intervals(&mut result, points);
    for signal in signals {
        sparse(&mut result, &inverse, side, signal);
    }
    Ok(result)
}

/// Average order-dependent radial prefix excess against the optimal radial
/// sort.
fn prefix_radius_excess(points: &[[u32; 3]], side: u32) -> f64 {
    let actual: Vec<_> = points.iter().map(|&point| radius(point, side)).collect();
    let mut ideal = actual.clone();
    ideal.sort_unstable_by(f64::total_cmp);
    let mut actual_sum = 0.0;
    let mut ideal_sum = 0.0;
    let mut excess = 0.0;
    for (index, (&value, &minimum)) in actual.iter().zip(&ideal).enumerate() {
        actual_sum += value;
        ideal_sum += minimum;
        excess += (actual_sum - ideal_sum) / (index + 1) as f64;
    }
    (excess / points.len() as f64).max(0.0)
}

/// Measure interval bounds using identical offsets for each curve at a size.
fn intervals(result: &mut Measurements, points: &[[u32; 3]]) {
    let bounds = IntervalBounds::new(points);
    for (split, seed) in [("train", TRAIN_SEED), ("eval", EVAL_SEED)] {
        for length in interval_lengths(points.len()) {
            let starts = interval_starts(points.len(), length, seed);
            let mut boxes = Vec::with_capacity(starts.len());
            let mut diameters = Vec::with_capacity(starts.len());
            for start in starts {
                let (volume, diameter) = bounds.query(start, length);
                boxes.push(volume as f64 / length as f64);
                diameters.push(f64::from(diameter) / (length as f64).cbrt());
            }
            result.distribution(&format!("interval_{split}_{length}_bbox"), &mut boxes, &format!("{split} length {length} bounding box"), "Exact inclusive axis-aligned bounding-box voxel volume divided by interval cardinality; 256 seeded starts with replacement, identical across families. Lengths are sorted unique {16,64,256,1024,4096,N/8,N/4}, restricted to 1..=N.");
            result.distribution(&format!("interval_{split}_{length}_diameter"), &mut diameters, &format!("{split} length {length} diameter"), "Exact L-infinity diameter (largest coordinate range) divided by the cube root of interval cardinality; 256 identical seeded starts with replacement at each size-dependent interval length.");
        }
    }
}

/// Sorted distinct fixed and grid-relative interval lengths valid at this size.
pub(super) fn interval_lengths(count: usize) -> Vec<usize> {
    let mut lengths: Vec<_> = BASE_INTERVAL_LENGTHS
        .into_iter()
        .chain([count / 8, count / 4])
        .filter(|&length| length > 0 && length <= count)
        .collect();
    lengths.sort_unstable();
    lengths.dedup();
    lengths
}

/// Reproduce one split's window starts without depending on a random crate.
fn interval_starts(count: usize, length: usize, seed: u64) -> Vec<usize> {
    let mut state = seed ^ length as u64 ^ (count as u64).rotate_left(17);
    (0..INTERVAL_SAMPLES)
        .map(|_| {
            state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mut value = state;
            value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            value ^= value >> 31;
            (value % (count - length + 1) as u64) as usize
        })
        .collect()
}

/// Exact extrema of a nonempty voxel set.
#[derive(Clone, Copy)]
struct Bounds {
    /// Minimum coordinate on each physical axis.
    low: [u32; 3],
    /// Maximum coordinate on each physical axis.
    high: [u32; 3],
}

impl Bounds {
    /// Scan a nonempty point set directly.
    fn from_points(points: &[[u32; 3]]) -> Self {
        let mut bounds = Self {
            low: points[0],
            high: points[0],
        };
        for &point in &points[1..] {
            bounds.add(point);
        }
        bounds
    }

    /// Expand the extrema to include one voxel.
    fn add(&mut self, point: [u32; 3]) {
        self.merge(Self {
            low: point,
            high: point,
        });
    }

    /// Combine exact extrema of two point sets.
    fn merge(&mut self, other: Self) {
        for axis in 0..3 {
            self.low[axis] = self.low[axis].min(other.low[axis]);
            self.high[axis] = self.high[axis].max(other.high[axis]);
        }
    }

    /// Return inclusive voxel-box volume and exact L-infinity diameter.
    fn measure(self) -> (u64, u32) {
        let ranges = array::from_fn::<_, 3, _>(|axis| self.high[axis] - self.low[axis]);
        (
            ranges.iter().map(|&range| u64::from(range + 1)).product(),
            *ranges.iter().max().unwrap(),
        )
    }
}

/// Cached exact boxes for 64-point rank chunks, retaining direct fringe scans.
struct IntervalBounds<'a> {
    /// Full traversal used to scan partial chunks at either end.
    points: &'a [[u32; 3]],
    /// Exact box of each consecutive rank chunk.
    chunks: Vec<Bounds>,
}

impl<'a> IntervalBounds<'a> {
    /// Scan each point once to prepare exact chunk extrema.
    fn new(points: &'a [[u32; 3]]) -> Self {
        Self {
            points,
            chunks: points
                .chunks(BOUNDS_CHUNK_SIZE)
                .map(Bounds::from_points)
                .collect(),
        }
    }

    /// Query a nonempty interval by merging full chunks and scanning fringes.
    fn query(&self, start: usize, length: usize) -> (u64, u32) {
        let end = start + length;
        let first_full = start.div_ceil(BOUNDS_CHUNK_SIZE) * BOUNDS_CHUNK_SIZE;
        let after_full = end / BOUNDS_CHUNK_SIZE * BOUNDS_CHUNK_SIZE;
        if first_full >= after_full {
            return interval_bounds(&self.points[start..end]);
        }
        let mut bounds = self.chunks[first_full / BOUNDS_CHUNK_SIZE];
        for &chunk in
            &self.chunks[first_full / BOUNDS_CHUNK_SIZE + 1..after_full / BOUNDS_CHUNK_SIZE]
        {
            bounds.merge(chunk);
        }
        for &point in self.points[start..first_full]
            .iter()
            .chain(&self.points[after_full..end])
        {
            bounds.add(point);
        }
        bounds.measure()
    }
}

/// Brute-force bounds for short intervals and independent cache comparisons.
fn interval_bounds(points: &[[u32; 3]]) -> (u64, u32) {
    Bounds::from_points(points).measure()
}

/// Evaluate thresholded feature contacts, components, and projection proxies.
fn sparse(result: &mut Measurements, inverse: &[usize], side: u32, signal: &Signal) {
    let rank_features = if signal.kind == "iid" {
        feature_ids((0..inverse.len()).map(iid_hot))
    } else {
        let bins = feature_bins(&signal.values);
        (0..inverse.len())
            .map(|rank| bins[rank * 64 / inverse.len()])
            .collect()
    };
    let features: Vec<_> = inverse.iter().map(|&rank| rank_features[rank]).collect();
    let mut parents: Vec<_> = (0..inverse.len()).collect();
    let mut false_contacts = 0;
    let mut hot_edges = 0;
    for cell in 0..inverse.len() {
        if features[cell] == 0 {
            continue;
        }
        for neighbor in positive_neighbors(cell, side).into_iter().flatten() {
            if features[neighbor] == 0 {
                continue;
            }
            hot_edges += 1;
            if features[cell] != features[neighbor] {
                false_contacts += 1;
            } else {
                let root = find(&mut parents, cell);
                let other = find(&mut parents, neighbor);
                parents[root] = other;
            }
        }
    }
    let components = features
        .iter()
        .enumerate()
        .filter(|&(cell, &feature)| feature != 0 && find(&mut parents, cell) == cell)
        .count();
    let feature_count = *rank_features.iter().max().unwrap() as usize;
    let (occlusion, mixing) = projection_proxies(&features, side);
    let key = format!("fixture_{}", signal.key.replace('-', "_"));
    result.record(&format!("{key}_false_contacts"), false_contacts as f64, &format!("{} false feature contacts", signal.label), "edges", "lower", "Undirected face-neighbor edges joining distinct contiguous above-threshold rank features; exhaustive. Adjacent visible voxels from the same feature do not count.");
    result.record(&format!("{key}_false_contact_rate"), if hot_edges == 0 { 0.0 } else { false_contacts as f64 / hot_edges as f64 }, &format!("{} false-contact fraction", signal.label), "fraction", "lower", "False inter-feature face contacts divided by all face edges with two visible endpoints; zero when no such edge exists.");
    result.record(&format!("{key}_components"), components as f64, &format!("{} feature components", signal.label), "count", "lower", "Total 6-connected spatial components, keeping each contiguous above-threshold rank feature separate. Face-continuous rank intervals should each form one component.");
    result.record(&format!("{key}_component_excess"), components.saturating_sub(feature_count) as f64, &format!("{} component excess", signal.label), "count", "lower", "Spatial component count minus the number of contiguous above-threshold rank features; measures fragmentation, particularly when a traversal has jumps.");
    result.record(&format!("{key}_occlusion"), occlusion, &format!("{} occlusion proxy", signal.label), "fraction", "lower", "Across six fixed orthographic integer projections, mean fraction of visible voxels beyond one voxel per occupied projected lattice address. Equal projected addresses define overlap; voxel footprints and shading are omitted. This is a proxy, not a user study.");
    result.record(&format!("{key}_projection_mixing"), mixing, &format!("{} projected feature mixing", signal.label), "fraction", "lower", "Across the same six cameras, mean fraction of occupied projected lattice addresses containing multiple distinct rank features. This is a proxy, not perceptual visibility or a user study.");
}

/// Assign a positive ID to every contiguous above-threshold entropy feature.
fn feature_bins(values: &[f64]) -> Vec<u32> {
    feature_ids(values.iter().map(|&value| value >= THRESHOLD))
}

/// Assign separate IDs to maximal contiguous true runs of any rank fixture.
fn feature_ids(hot: impl Iterator<Item = bool>) -> Vec<u32> {
    let mut feature = 0;
    let mut previous_hot = false;
    hot.map(|hot| {
        if hot && !previous_hot {
            feature += 1;
        }
        previous_hot = hot;
        if hot { feature } else { 0 }
    })
    .collect()
}

/// Fixed per-rank sparse-control hash shared exactly with the HTML viewer.
fn iid_hot(rank: usize) -> bool {
    let mut value = rank as u32 ^ 0x9e37_79b9;
    value = (value ^ (value >> 16)).wrapping_mul(0x7feb_352d);
    value = (value ^ (value >> 15)).wrapping_mul(0x846c_a68b);
    value ^= value >> 16;
    value.is_multiple_of(32)
}

/// Compute overlap proxies for three axial and three diagonal camera
/// directions.
fn projection_proxies(features: &[u32], side: u32) -> (f64, f64) {
    let hot = features.iter().filter(|&&feature| feature != 0).count();
    if hot == 0 {
        return (0.0, 0.0);
    }
    let mut occlusion = 0.0;
    let mut mixing = 0.0;
    for camera in 0..6 {
        let mut pixels: HashMap<(i32, i32), (u32, bool)> = HashMap::new();
        for (cell, &feature) in features.iter().enumerate() {
            if feature == 0 {
                continue;
            }
            let [x, y, z] = coordinates(cell, side).map(|coordinate| coordinate as i32);
            let projected = match camera {
                0 => (y, z),
                1 => (x, z),
                2 => (x, y),
                3 => (x - y, x + y - 2 * z),
                4 => (x - y, x + y + 2 * z),
                _ => (x + y, x - y - 2 * z),
            };
            let (first_feature, mixed) = pixels.entry(projected).or_insert((feature, false));
            *mixed |= *first_feature != feature;
        }
        occlusion += 1.0 - pixels.len() as f64 / hot as f64;
        mixing += pixels.values().filter(|(_, mixed)| *mixed).count() as f64 / pixels.len() as f64;
    }
    (occlusion / 6.0, mixing / 6.0)
}

/// Find a disjoint-set representative with iterative path compression.
fn find(parents: &mut [usize], mut cell: usize) -> usize {
    while parents[cell] != cell {
        parents[cell] = parents[parents[cell]];
        cell = parents[cell];
    }
    cell
}

/// Return each undirected face-neighbor edge once through positive directions.
fn positive_neighbors(cell: usize, side: u32) -> [Option<usize>; 3] {
    let point = coordinates(cell, side);
    let side = side as usize;
    [
        (point[0] as usize + 1 < side).then_some(cell + 1),
        (point[1] as usize + 1 < side).then_some(cell + side),
        (point[2] as usize + 1 < side).then_some(cell + side * side),
    ]
}

/// Convert a voxel to a row-major address with x varying fastest.
fn address([x, y, z]: [u32; 3], side: u32) -> usize {
    (x + side * (y + side * z)) as usize
}

/// Invert a row-major address with x varying fastest.
fn coordinates(cell: usize, side: u32) -> [u32; 3] {
    let cell = cell as u32;
    [cell % side, cell / side % side, cell / (side * side)]
}

/// Manhattan distance between two voxels.
pub(super) fn manhattan(left: [u32; 3], right: [u32; 3]) -> u32 {
    (0..3).map(|axis| left[axis].abs_diff(right[axis])).sum()
}

/// Euclidean distance between two voxels.
fn euclidean(left: [u32; 3], right: [u32; 3]) -> f64 {
    (0..3)
        .map(|axis| f64::from(left[axis].abs_diff(right[axis])).powi(2))
        .sum::<f64>()
        .sqrt()
}

/// Normalized L-infinity distance from the geometric center.
pub(super) fn radius(point: [u32; 3], side: u32) -> f64 {
    f64::from(
        point
            .into_iter()
            .map(|coordinate| (2 * coordinate).abs_diff(side - 1))
            .max()
            .unwrap(),
    ) / f64::from(side - 1)
}

/// Nearest-rank percentile of an already sorted, nonempty sample.
fn percentile(sorted: &[f64], percent: usize) -> f64 {
    sorted[(sorted.len() * percent).div_ceil(100).saturating_sub(1)]
}

#[cfg(test)]
/// Small independent geometry and invariance checks for the measurements.
mod tests {
    use super::*;

    /// Count the twelve cube edges and independently known box dimensions.
    #[test]
    fn independent_cube_geometry_and_edge_count() {
        let points: Vec<_> = (0..8).map(|cell| coordinates(cell, 2)).collect();
        assert_eq!(interval_bounds(&points), (8, 1));
        assert_eq!(
            (0..8)
                .map(|cell| positive_neighbors(cell, 2).iter().flatten().count())
                .sum::<usize>(),
            12
        );
        for (cell, &point) in points.iter().enumerate() {
            assert_eq!(address(point, 2), cell);
        }
        assert_eq!(percentile(&[1.0, 2.0, 3.0, 4.0], 95), 4.0);
    }

    /// Cached boxes match direct scans at boundaries and partial final chunks.
    #[test]
    fn cached_interval_bounds_match_brute_force_across_chunk_boundaries() {
        let points: Vec<_> = (0..333)
            .map(|rank| [rank * 17 % 29, rank * 7 % 31, rank * 13 % 37])
            .collect();
        let bounds = IntervalBounds::new(&points);
        for start in 0..points.len() {
            for length in [
                1,
                2,
                16,
                63,
                64,
                65,
                127,
                128,
                129,
                200,
                points.len() - start,
            ] {
                if start + length <= points.len() {
                    assert_eq!(
                        bounds.query(start, length),
                        interval_bounds(&points[start..start + length]),
                        "start {start} length {length}"
                    );
                }
            }
        }
    }

    /// Grid-relative intervals cover large scales without duplicate lengths.
    #[test]
    fn interval_lengths_include_sorted_unique_grid_fractions() {
        assert_eq!(
            interval_lengths(16usize.pow(3)),
            [16, 64, 256, 512, 1024, 4096]
        );
        assert_eq!(
            interval_lengths(32usize.pow(3)),
            [16, 64, 256, 1024, 4096, 8192]
        );
        assert_eq!(
            interval_lengths(64usize.pow(3)),
            [16, 64, 256, 1024, 4096, 32768, 65536]
        );
    }

    /// Radial prefix excess changes with order but survives rigid reflection.
    #[test]
    fn radial_metric_depends_on_order_and_respects_rigid_reflection() {
        let mut points: Vec<_> = (0..64).map(|cell| coordinates(cell, 4)).collect();
        points.sort_by_key(|&point| {
            point
                .into_iter()
                .map(|coordinate| (2 * coordinate).abs_diff(3))
                .max()
                .unwrap()
        });
        assert_eq!(prefix_radius_excess(&points, 4), 0.0);
        points.reverse();
        let excess = prefix_radius_excess(&points, 4);
        assert!(excess > 0.0);
        let reflected: Vec<_> = points
            .iter()
            .map(|point| point.map(|coordinate| 3 - coordinate))
            .collect();
        assert_eq!(prefix_radius_excess(&reflected, 4), excess);
    }

    /// Rank runs get distinct IDs and split seeds generate separate starts.
    #[test]
    fn fixtures_keep_separate_runs_and_seed_splits() {
        let labels = feature_bins(&[0.25, 8.0, 8.0, 0.25, 7.0]);
        assert_eq!(labels, [0, 1, 1, 0, 2]);
        assert_eq!(
            interval_starts(4096, 64, TRAIN_SEED),
            interval_starts(4096, 64, TRAIN_SEED)
        );
        assert_ne!(
            interval_starts(4096, 64, TRAIN_SEED),
            interval_starts(4096, 64, EVAL_SEED)
        );
        assert!(
            interval_starts(4096, 64, TRAIN_SEED)
                .iter()
                .all(|&start| start + 64 <= 4096)
        );
    }

    /// Match the viewer's independently specified per-rank sparse hot counts.
    #[test]
    fn iid_control_matches_viewer_hot_counts() {
        for (side, expected) in [(16usize, 111), (32, 971)] {
            let hot = (0..side.pow(3)).filter(|&rank| iid_hot(rank)).count();
            assert_eq!(hot, expected, "side {side}");
        }
    }

    /// A single visible voxel has no projection overlap or feature mixing.
    #[test]
    fn projection_overlap_is_zero_for_one_visible_voxel() {
        let mut features = vec![0; 8];
        features[0] = 1;
        assert_eq!(projection_proxies(&features, 2), (0.0, 0.0));
        features[1] = 200;
        let (occlusion, mixing) = projection_proxies(&features, 2);
        assert!(occlusion > 0.0 && mixing > 0.0);
    }

    /// Distinguish false feature contacts from a fragmented single feature.
    #[test]
    fn sparse_contacts_and_components_match_independent_toy_geometry() {
        let mut signal = Signal {
            key: "toy",
            label: "Toy",
            kind: "binned",
            description: "Test fixture",
            values: vec![0.25; 64],
        };
        signal.values[0] = 8.0;
        signal.values[16] = 8.0;
        let mut measured = Measurements::new();
        sparse(&mut measured, &(0..8).collect::<Vec<_>>(), 2, &signal);
        // Row-major cells zero and two share one y-directed face edge, but
        // their noncontiguous hot ranks identify two distinct features.
        assert_eq!(measured.values["fixture_toy_false_contacts"], 1.0);
        assert_eq!(measured.values["fixture_toy_components"], 2.0);
        assert_eq!(measured.values["fixture_toy_component_excess"], 0.0);
        signal.values.fill(0.25);
        signal.values[..=8].fill(8.0);
        let mut measured = Measurements::new();
        // Adjacent ranks zero and one now occupy opposite cube corners.
        sparse(&mut measured, &[0, 2, 3, 4, 5, 6, 7, 1], 2, &signal);
        assert_eq!(measured.values["fixture_toy_false_contacts"], 0.0);
        assert_eq!(measured.values["fixture_toy_component_excess"], 1.0);
    }
}
