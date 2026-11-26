//! Reproducible, offline visual atlas built from the Rust curve
//! implementations.

use std::{fs, path::Path};

use anyhow::{Context, Result, ensure};
use serde::Serialize;
use spacecurve::curve_from_name;

/// Published reference curves used only for comparison in the atlas.
mod reference;
/// Shape and connected-region comparisons on common grids.
pub mod shapes;

/// Measurements on all face-neighbor pairs and all consecutive path steps.
#[derive(Serialize)]
struct Metrics {
    /// Unit path steps along each physical coordinate axis.
    axis_steps: Vec<usize>,
    /// Consecutive ranks whose Manhattan distance is not one.
    jumps: usize,
    /// Mean absolute rank gap over undirected grid-neighbor edges.
    mean_neighbor_gap: f64,
    /// R7 95th percentile of the same gaps.
    p95_neighbor_gap: f64,
    /// Largest rank gap over those edges.
    max_neighbor_gap: usize,
}

/// A curve approximation and its exact, bounded-grid measurements.
#[derive(Serialize)]
struct Curve {
    /// Stable reference used by selectors and transfer presets.
    key: String,
    /// Registry or reference-family key.
    family: String,
    /// Human-readable family name.
    label: String,
    /// Number of coordinate axes.
    dimension: u32,
    /// Refinement levels in the family's own radix.
    order: u32,
    /// Cells per coordinate axis.
    side: u32,
    /// Integer coordinates in traversal order, taken from Rust.
    points: Vec<Vec<u32>>,
    /// Exhaustive measurements at this resolution.
    metrics: Metrics,
}

impl Curve {
    /// Measure and package a complete approximation.
    fn new(
        family: &str,
        label: &str,
        dimension: u32,
        order: u32,
        side: u32,
        points: Vec<Vec<u32>>,
    ) -> Self {
        let metrics = measure(&points, side);
        Self {
            key: format!("{family}-{dimension}-{order}"),
            family: family.to_string(),
            label: label.to_string(),
            dimension,
            order,
            side,
            points,
            metrics,
        }
    }
}

/// A finite, lossless rank-transfer preset.
#[derive(Serialize)]
struct Transfer {
    /// Visible preset label.
    label: &'static str,
    /// Source curve key.
    source: &'static str,
    /// Destination curve key.
    target: &'static str,
}

/// Distortion of actual source grid neighbors after an equal-rank
/// rearrangement.
#[derive(Serialize)]
struct TransferMetrics {
    /// Source approximation key.
    source: String,
    /// Destination approximation key.
    target: String,
    /// Curve family shared by the two approximations.
    family: String,
    /// Number of undirected source grid edges measured.
    neighbors: usize,
    /// Mean target Euclidean separation, in target cell widths.
    mean_target_distance: f64,
    /// R7 95th percentile of target separation, in target cell widths.
    p95_target_distance: f64,
    /// Maximum target separation, in target cell widths.
    max_target_distance: f64,
    /// Fraction of source grid edges that remain face-adjacent in the target.
    face_neighbor_fraction: f64,
}

/// All source data embedded into the standalone HTML file.
#[derive(Serialize)]
struct Atlas {
    /// Version of the template/data contract.
    version: u32,
    /// Complete approximations with exhaustive measurements.
    curves: Vec<Curve>,
    /// Equal-cardinality mappings available in the linked views.
    transfers: Vec<Transfer>,
    /// Exhaustive measurements of the dimensional rearrangements.
    transfer_metrics: Vec<TransferMetrics>,
}

/// Write an offline interactive atlas and a compact measurement JSON companion.
///
/// The companion replaces the output extension with `metrics.json`. Parent
/// directories must already exist. The HTML includes every point and needs no
/// server, JavaScript libraries, or network access.
pub fn write(output: &Path) -> Result<()> {
    let atlas = build()?;
    let template = include_str!("../../assets/loom-atlas.html");
    ensure!(
        template.matches("__LOOM_DATA__").count() == 1,
        "atlas template must contain exactly one data placeholder"
    );
    let data = serde_json::to_string(&atlas)?;
    let html = template.replace("__LOOM_DATA__", &data);
    // Keep machine-readable measurements small: omit the coordinates here.
    let mut measurements = serde_json::to_value(&atlas)?;
    for curve in measurements["curves"]
        .as_array_mut()
        .expect("serialized curves array")
    {
        curve
            .as_object_mut()
            .expect("serialized curve object")
            .remove("points");
    }
    measurements["method"] = serde_json::json!({
        "neighbors": "all undirected face-neighbor edges; absolute rank gap",
        "percentile": "R7 linear interpolation",
        "axis_steps": "consecutive ranks with Manhattan distance one, grouped by physical axis",
        "sampling": "none; exhaustive at each listed grid size"
    });
    fs::write(output, html).with_context(|| format!("write {}", output.display()))?;
    let metrics_path = output.with_extension("metrics.json");
    fs::write(&metrics_path, serde_json::to_string_pretty(&measurements)?)
        .with_context(|| format!("write {}", metrics_path.display()))?;
    Ok(())
}

/// Generate only the bounded grids used by the atlas, directly from Rust.
fn build() -> Result<Atlas> {
    let mut curves = Vec::new();
    for (dimension, orders) in [(2, 1..=4), (3, 1..=3), (4, 2..=2), (6, 1..=1)] {
        for order in orders {
            let side = 3u32.pow(order);
            let curve = curve_from_name("loom", dimension, side)?;
            let points = (0..curve.length())
                .map(|rank| curve.point(rank).to_vec())
                .collect();
            curves.push(Curve::new("loom", "Loom", dimension, order, side, points));
        }
    }
    for family in reference::Family::ALL {
        let (key, label) = family.names();
        for (dimension, order) in [(2, 3), (2, 4), (3, 2), (3, 3)] {
            curves.push(Curve::new(
                key,
                label,
                dimension,
                order,
                3u32.pow(order),
                family.points(dimension, order),
            ));
        }
    }
    for family in ["hilbert", "zorder"] {
        for (dimension, order) in [(2, 5), (3, 3), (3, 5)] {
            let side = 2u32.pow(order);
            let curve = curve_from_name(family, dimension, side)?;
            let points = (0..curve.length())
                .map(|rank| curve.point(rank).to_vec())
                .collect();
            curves.push(Curve::new(
                family,
                curve.name(),
                dimension,
                order,
                side,
                points,
            ));
        }
    }
    let transfers = vec![
        Transfer {
            label: "3D → 2D · 729 cells",
            source: "loom-3-2",
            target: "loom-2-3",
        },
        Transfer {
            label: "2D → 3D · 729 cells",
            source: "loom-2-3",
            target: "loom-3-2",
        },
        Transfer {
            label: "4D → 2D · 6,561 cells",
            source: "loom-4-2",
            target: "loom-2-4",
        },
        Transfer {
            label: "6D → 2D · 729 cells",
            source: "loom-6-1",
            target: "loom-2-3",
        },
        Transfer {
            label: "6D → 3D · 729 cells",
            source: "loom-6-1",
            target: "loom-3-2",
        },
        Transfer {
            label: "3D → 6D · 729 cells",
            source: "loom-3-2",
            target: "loom-6-1",
        },
    ];
    let mut transfer_metrics = Vec::new();
    for transfer in &transfers {
        for (source, target) in [
            (transfer.source, transfer.target),
            (transfer.target, transfer.source),
        ] {
            if !transfer_metrics
                .iter()
                .any(|entry: &TransferMetrics| entry.source == source && entry.target == target)
            {
                let source = curves
                    .iter()
                    .find(|curve| curve.key == source)
                    .expect("preset source exists");
                let target = curves
                    .iter()
                    .find(|curve| curve.key == target)
                    .expect("preset target exists");
                transfer_metrics.push(measure_transfer(source, target));
            }
        }
    }
    for family in reference::Family::ALL {
        let (key, _) = family.names();
        let square = curves
            .iter()
            .find(|curve| curve.key == format!("{key}-2-3"))
            .expect("reference square exists");
        let cube = curves
            .iter()
            .find(|curve| curve.key == format!("{key}-3-2"))
            .expect("reference cube exists");
        transfer_metrics.push(measure_transfer(cube, square));
        transfer_metrics.push(measure_transfer(square, cube));
    }
    Ok(Atlas {
        version: 1,
        curves,
        transfers,
        transfer_metrics,
    })
}

/// Measure the mapped distance for each positive-axis edge of the source grid.
fn measure_transfer(source: &Curve, target: &Curve) -> TransferMetrics {
    assert_eq!(source.points.len(), target.points.len());
    let mut ranks = vec![0; source.points.len()];
    for (rank, point) in source.points.iter().enumerate() {
        ranks[address(point, source.side as usize)] = rank;
    }
    let mut distances = Vec::new();
    let mut adjacent = 0;
    for (rank, point) in source.points.iter().enumerate() {
        let base = address(point, source.side as usize);
        let mut stride = 1;
        for &coordinate in point {
            if coordinate + 1 < source.side {
                let other = ranks[base + stride];
                let mut squared = 0;
                let mut manhattan = 0;
                for (a, b) in target.points[rank].iter().zip(&target.points[other]) {
                    let delta = a.abs_diff(*b);
                    squared += delta * delta;
                    manhattan += delta;
                }
                distances.push(f64::from(squared).sqrt());
                adjacent += usize::from(manhattan == 1);
            }
            stride *= source.side as usize;
        }
    }
    distances.sort_unstable_by(f64::total_cmp);
    TransferMetrics {
        source: source.key.clone(),
        target: target.key.clone(),
        family: source.family.clone(),
        neighbors: distances.len(),
        mean_target_distance: distances.iter().sum::<f64>() / distances.len() as f64,
        p95_target_distance: p95_r7(&distances),
        max_target_distance: *distances.last().expect("nontrivial transfer grid"),
        face_neighbor_fraction: adjacent as f64 / distances.len() as f64,
    }
}

/// R7 95th percentile of ascending, non-empty `sorted` values: linear
/// interpolation between the closest ranks.
fn p95_r7(sorted: &[f64]) -> f64 {
    let position = (sorted.len() - 1) as f64 * 0.95;
    let lower = position.floor() as usize;
    let upper = position.ceil() as usize;
    sorted[lower] + (sorted[upper] - sorted[lower]) * position.fract()
}

/// Row-major address for a point; used only as an independent inverse table.
fn address(point: &[u32], side: usize) -> usize {
    point
        .iter()
        .rev()
        .fold(0, |index, &value| index * side + value as usize)
}

/// Exhaustively measure grid edges without sampling or curve-specific
/// shortcuts.
fn measure(points: &[Vec<u32>], side: u32) -> Metrics {
    let dimension = points[0].len();
    let mut ranks = vec![0; points.len()];
    for (rank, point) in points.iter().enumerate() {
        ranks[address(point, side as usize)] = rank;
    }
    let mut gaps = Vec::new();
    for (rank, point) in points.iter().enumerate() {
        let base = address(point, side as usize);
        let mut stride = 1;
        for &coordinate in point {
            if coordinate + 1 < side {
                gaps.push(rank.abs_diff(ranks[base + stride]));
            }
            stride *= side as usize;
        }
    }
    gaps.sort_unstable();
    let p95 = p95_r7(&gaps.iter().map(|&gap| gap as f64).collect::<Vec<_>>());
    let mut axis_steps = vec![0; dimension];
    let mut jumps = 0;
    for pair in points.windows(2) {
        let distance: u32 = pair[0]
            .iter()
            .zip(&pair[1])
            .map(|(a, b)| a.abs_diff(*b))
            .sum();
        if distance == 1 {
            let axis = pair[0]
                .iter()
                .zip(&pair[1])
                .position(|(a, b)| a != b)
                .expect("one changing axis");
            axis_steps[axis] += 1;
        } else {
            jumps += 1;
        }
    }
    Metrics {
        axis_steps,
        jumps,
        mean_neighbor_gap: gaps.iter().sum::<usize>() as f64 / gaps.len() as f64,
        p95_neighbor_gap: p95,
        max_neighbor_gap: *gaps.last().expect("nontrivial grid"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn measurements_have_independently_computable_small_grid_values() {
        let curve = curve_from_name("loom", 2, 3).unwrap();
        let points: Vec<_> = (0..curve.length())
            .map(|rank| curve.point(rank).to_vec())
            .collect();
        let metrics = measure(&points, 3);
        assert_eq!(metrics.axis_steps, [6, 2]);
        assert_eq!(metrics.jumps, 0);
        assert_eq!(metrics.mean_neighbor_gap, 2.0);
        assert_eq!(metrics.p95_neighbor_gap, 5.0);
        assert_eq!(metrics.max_neighbor_gap, 5);
        let curve = Curve::new("loom", "Loom", 2, 1, 3, points);
        let identity = measure_transfer(&curve, &curve);
        assert_eq!(identity.neighbors, 12);
        assert_eq!(identity.mean_target_distance, 1.0);
        assert_eq!(identity.p95_target_distance, 1.0);
        assert_eq!(identity.max_target_distance, 1.0);
        assert_eq!(identity.face_neighbor_fraction, 1.0);
    }
}
