//! Reproducible center-out 3D comparison and self-contained HTML study report.

use std::{collections::BTreeMap, fs, path::Path};

use anyhow::{Context, Result, ensure};
use serde::Serialize;
use serde_json::{Value, json};
use spacecurve::{
    SpaceCurve, curve_from_name,
    curves::accretion::{Accretion, Profile},
};

mod metrics;

/// Exact finite-grid resolutions used in the study.
const SIDES: [u32; 3] = [16, 32, 64];
/// Source asset with exactly one embedded-data placeholder.
const TEMPLATE: &str = include_str!("../../assets/accretion-lab.html");

/// Rank-binned scalar fixture shared unchanged by every curve.
#[derive(Serialize)]
pub(super) struct Signal {
    /// Stable signal identifier used in metric keys.
    pub(super) key: &'static str,
    /// Display name.
    pub(super) label: &'static str,
    /// Binned fixture or per-rank deterministic independent-control sample.
    pub(super) kind: &'static str,
    /// Exact fixture construction.
    description: &'static str,
    /// Sixty-four bin values, or an empty array for the per-rank iid control.
    pub(super) values: Vec<f64>,
}

/// A finite traversal and its measured scalar results.
#[derive(Serialize)]
struct CurveRecord {
    /// Stable family-and-size identifier.
    key: String,
    /// Family identifier shared across sizes.
    family: String,
    /// Human-readable family name.
    label: String,
    /// Native side length.
    side: u32,
    /// Exact HTML geometry for sides 16 and 32; empty for side-64 records.
    points: Vec<[u32; 3]>,
    /// Exhaustive and sampled scalar measurements.
    metrics: BTreeMap<String, f64>,
    /// Construction and finite-grid qualification of this order.
    description: String,
}

/// Write a standalone study HTML file and companion metrics JSON and CSV files.
///
/// HTML includes measurements for all sizes and geometry for sides 16 and 32.
/// Companion `metrics.json` includes all measurements without any point arrays.
/// Values are computed during this invocation; the report asserts no novelty
/// proof.
pub fn write(output: &Path) -> Result<()> {
    let directory = output
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(directory).with_context(|| format!("create {}", directory.display()))?;
    ensure!(
        TEMPLATE.matches("__ACCRETION_DATA__").count() == 1,
        "study template requires exactly one data placeholder"
    );
    let signals = signals();
    let mut curves = Vec::new();
    let mut labels = BTreeMap::new();
    for side in SIDES {
        for (family, label, description, points) in study_orders(side)? {
            eprintln!("measuring {family} {side}³ ({} voxels)", points.len());
            let measured = metrics::evaluate(&points, side, &signals)?;
            labels.extend(measured.labels);
            curves.push(CurveRecord {
                key: format!("{family}-{side}"),
                family,
                label,
                side,
                points: if side <= 32 { points } else { Vec::new() },
                metrics: measured.values,
                description,
            });
        }
    }
    let method = method();
    let companion_curves: Vec<_> = curves
        .iter()
        .map(|curve| {
            json!({
                "key": &curve.key,
                "family": &curve.family,
                "label": &curve.label,
                "side": curve.side,
                "metrics": &curve.metrics,
                "description": &curve.description,
            })
        })
        .collect();
    let companion = json!({"version": 1, "curves": companion_curves, "signals": &signals, "metricLabels": &labels, "method": &method});
    fs::write(
        directory.join("metrics.json"),
        serde_json::to_vec_pretty(&companion)?,
    )?;
    write_csv(&directory.join("metrics.csv"), &curves)?;
    let data = json!({"version": 1, "curves": &curves, "signals": &signals, "metricLabels": &labels, "method": &method});
    // Escaping less-than signs prevents a serialized description from ending
    // the data script element. The replacement remains valid JSON.
    let embedded = serde_json::to_string(&data)?.replace('<', "\\u003c");
    fs::write(output, TEMPLATE.replace("__ACCRETION_DATA__", &embedded))
        .with_context(|| format!("write {}", output.display()))?;
    Ok(())
}

/// Construct exact fixture bins, without adding noise or per-curve variation.
fn signals() -> Vec<Signal> {
    let mut single = vec![0.25; 64];
    single[28..=35].fill(8.0);
    let mut four = vec![0.25; 64];
    for (start, value) in [(8, 8.0), (22, 7.0), (36, 6.0), (50, 7.5)] {
        four[start..start + 4].fill(value);
    }
    let striped = (0..64)
        .map(|bin| if (bin / 2) % 4 == 1 { 7.5 } else { 0.25 })
        .collect();
    vec![
        Signal {
            key: "single-burst",
            label: "Single burst",
            kind: "binned",
            description: "64 bins; background 0.25; bins 28 through 35 inclusive equal 8.0.",
            values: single,
        },
        Signal {
            key: "four-bursts",
            label: "Four bursts",
            kind: "binned",
            description: "64 bins; background 0.25; bins 8–11 equal 8.0, 22–25 equal 7.0, 36–39 equal 6.0, and 50–53 equal 7.5, inclusive.",
            values: four,
        },
        Signal {
            key: "striped-bursts",
            label: "Striped bursts",
            kind: "binned",
            description: "64 bins; background 0.25; bins with floor(bin/2) modulo 4 equal to 1 have value 7.5.",
            values: striped,
        },
        Signal {
            key: "iid",
            label: "I.i.d. sparse control",
            kind: "iid",
            description: "Per-rank fixed hash sample: 7.5 when hash(rank) modulo 32 is zero, otherwise 0.25. This single deterministic realization is a control; iid occupancy has no expected gain under a voxel permutation.",
            values: Vec::new(),
        },
    ]
}

/// Materialize a registry curve at its exact native side length.
fn native_points(name: &str, side: u32) -> Result<Vec<[u32; 3]>> {
    let curve = curve_from_name(name, 3, side)?;
    Ok((0..curve.length())
        .map(|rank| {
            let point = curve.point(rank);
            [point[0], point[1], point[2]]
        })
        .collect())
}

/// Finite traversal construction returned by the study's baseline registry.
type StudyOrder = (String, String, String, Vec<[u32; 3]>);

/// Construct candidates and explicitly identified comparison baselines.
fn study_orders(side: u32) -> Result<Vec<StudyOrder>> {
    let mut orders = Vec::new();
    for (family, label, profile) in [
        ("accretion", "Accretion Balanced", Profile::Balanced),
        ("accretion-radial", "Accretion Radial", Profile::Radial),
        ("accretion-compact", "Accretion Compact", Profile::Compact),
    ] {
        let curve = Accretion::<u32, u64>::with_profile(side, profile)?;
        let points = (0..curve.length())
            .map(|rank| {
                let point = curve.point(rank);
                [point[0], point[1], point[2]]
            })
            .collect();
        orders.push((family.into(), label.into(), format!("Direct 3D Accretion profile constructor ({family}), outside the standard 2D/3D registry. Finite-grid measurements do not establish novelty or asymptotic locality."), points));
    }
    let hilbert = native_points("hilbert", side)?;
    orders.push((
        "hilbert".into(),
        "Hilbert".into(),
        "Actual repository 3D Hilbert traversal, with its native starting point and rank order."
            .into(),
        hilbert.clone(),
    ));
    let mut moore = native_points("moore", side)?;
    ensure!(
        is_closed(&moore),
        "Moore baseline is not face-closed at side {side}"
    );
    rotate_to_center(&mut moore, side);
    orders.push(("moore-center".into(), "Moore, center shifted".into(), "Actual repository 3D Moore traversal, cyclically rotated to the earliest native rank among nearest-center voxels. Face closure is checked before rotation.".into(), moore));
    let mut onion = native_points("onion", side)?;
    onion.reverse();
    orders.push(("onion-reversed".into(), "Onion, reversed".into(), "Actual repository Onion traversal in reverse rank order. Its 3D non-face-adjacent steps are retained and measured.".into(), onion));
    let mut hcurve = native_points("hcurve", side)?;
    let (family, label, description) = if is_closed(&hcurve) {
        rotate_to_center(&mut hcurve, side);
        (
            "hcurve-center",
            "H-curve, center shifted",
            "Actual repository 3D H-curve, cyclically rotated to its earliest nearest-center voxel after checking finite-grid face closure.",
        )
    } else {
        (
            "hcurve",
            "H-curve, native start",
            "Actual repository 3D H-curve, retaining native rank order because its endpoints are not face-adjacent at this study size.",
        )
    };
    orders.push((family.into(), label.into(), description.into(), hcurve));
    let mut radial: Vec<_> = hilbert.into_iter().enumerate().collect();
    radial.sort_unstable_by_key(|(rank, point)| {
        (
            point
                .iter()
                .map(|&coordinate| (2 * coordinate).abs_diff(side - 1))
                .max()
                .unwrap(),
            *rank,
        )
    });
    orders.push(("radial-hilbert".into(), "Radial-sort Hilbert control".into(), "Simple per-voxel control: sort all grid voxels by centered L-infinity radius, breaking ties by their actual Hilbert rank. This intentionally discontinuous baseline is not presented as a novel recursive curve.".into(), radial.into_iter().map(|(_, point)| point).collect()));
    Ok(orders)
}

/// Check every step, including closure, of a nonempty finite traversal.
fn is_closed(points: &[[u32; 3]]) -> bool {
    metrics::manhattan(points[0], *points.last().unwrap()) == 1
        && points
            .windows(2)
            .all(|pair| metrics::manhattan(pair[0], pair[1]) == 1)
}

/// Preserve a closed cycle while choosing its earliest nearest-center voxel.
fn rotate_to_center(points: &mut [[u32; 3]], side: u32) {
    let start = points
        .iter()
        .enumerate()
        .min_by_key(|(rank, point)| {
            (
                point
                    .iter()
                    .map(|&coordinate| u64::from((2 * coordinate).abs_diff(side - 1)).pow(2))
                    .sum::<u64>(),
                *rank,
            )
        })
        .map(|(rank, _)| rank)
        .unwrap();
    points.rotate_left(start);
}

/// Record sampling, fixture, camera, and interpretation choices in the
/// artifact.
fn method() -> Value {
    json!({
        "scope": "Finite-grid empirical comparison; no novelty, infinite-continuity, asymptotic-locality, or perceptual-performance proof is inferred.",
        "gridSides": SIDES,
        "embeddedSides": SIDES,
        "embeddedGeometrySides": [16, 32],
        "companionMetrics": "HTML contains measurements for all grid sizes and exact geometry for sides 16 and 32; side-64 point arrays are empty. metrics.json contains all grid sizes with every point array omitted. metrics.csv contains the same flat scalar rows.",
        "coordinates": "Integer voxel centers on [0, side-1]^3, x fastest in row-major addresses. Rank arrays contain every voxel once and never repeat a cycle's first voxel.",
        "radius": "L-infinity radius about geometric center ((side-1)/2 on each axis), normalized by (side-1)/2.",
        "intervalLengthRule": "Sorted unique {16,64,256,1024,4096,N/8,N/4}, restricted to nonempty lengths no larger than N=side^3.",
        "intervalLengthsBySide": SIDES.into_iter().map(|side| (side.to_string(), metrics::interval_lengths(side.pow(3) as usize))).collect::<BTreeMap<_, _>>(),
        "intervalBounds": "Exact cached AABBs for consecutive 64-point rank chunks; queries merge complete chunks and scan both partial fringes directly. Results equal brute-force extrema, with no interval subsampling or approximate boxes.",
        "intervalSamplesPerLengthPerSplit": metrics::INTERVAL_SAMPLES,
        "intervalSampling": "SplitMix64 starts sampled with replacement from 0 through N-k inclusive; seed mixed with interval length and grid volume. Same starts for all families. No wraparound intervals.",
        "trainSeed": metrics::TRAIN_SEED.to_string(),
        "evalSeed": metrics::EVAL_SEED.to_string(),
        "splitMeaning": "Train is reserved for exploratory candidate choices; eval uses separate starts. This generator does not tune or select candidates. A post-hoc comparison is not an independent held-out optimization claim.",
        "percentile": "Nearest-rank p95: sorted sample at ceil(0.95*n)-1; maxima cover the measured sample only unless stated exhaustive.",
        "exhaustive": ["in-bounds coverage and uniqueness", "all consecutive traversal steps", "all nonempty radial prefixes", "all undirected 6-neighbor spatial edges", "thresholded feature contacts and connected components", "all visible voxels in six fixed projections"],
        "entropyBins": 64,
        "rankToBin": "floor(rank * 64 / N)",
        "threshold": metrics::THRESHOLD,
        "thresholdComparison": "value >= threshold",
        "featureIdentity": "Each maximal contiguous above-threshold rank run is one feature; distinct features retain distinct IDs after spatial mapping. Binned signals repeat each bin across its corresponding rank interval; iid uses individual ranks.",
        "iidControl": "Per-rank occupancy uses one fixed deterministic hash realization: x=rank XOR 0x9e3779b9; x=(x XOR (x>>16))*0x7feb352d; x=(x XOR (x>>15))*0x846ca68b; x=x XOR (x>>16), with wrapping u32 multiplication. Entropy is 7.5 if x%32==0, otherwise 0.25. Independent Bernoulli occupancy is distributionally invariant under bijections; this fixed sample is not a statistical significance or expected visual gain claim.",
        "cameraDirections": [[1,0,0], [0,1,0], [0,0,1], [1,1,1], [1,1,-1], [1,-1,1]],
        "cameraProjectionCoordinates": ["(y,z)", "(x,z)", "(x,y)", "(x-y,x+y-2z)", "(x-y,x+y+2z)", "(x+y,x-y-2z)"],
        "projectionQualification": "Orthographic integer-address collision proxies with no voxel footprint, transparency, shading, perspective, or perceptual/user-study interpretation.",
        "baselineQualification": "Moore is center shifted only after exhaustive face-closure check. H-curve is shifted only if all finite steps, including closure, share faces. Center shifting minimizes squared Euclidean distance from the geometric center, breaking ties by native rank. Radial-sort Hilbert is an explicit simple voxel-sort control, not a novelty claim.",
        "interpretation": "Compare outward preference and locality jointly. Forward interval compactness and inverse spatial-neighbor rank separation are distinct metrics. A better starting radius alone says nothing about interval compactness or separation of sparse features. No scalar is a universal winner criterion."
    })
}

/// Write a long-form CSV row for every curve, size, metric, and measured value.
fn write_csv(output: &Path, curves: &[CurveRecord]) -> Result<()> {
    let mut csv = String::from("curve,family,side,metric,value\n");
    for curve in curves {
        for (field, value) in &curve.metrics {
            csv.push_str(&format!(
                "{},{},{},{},{}\n",
                curve.key, curve.family, curve.side, field, value
            ));
        }
    }
    fs::write(output, csv)?;
    Ok(())
}

#[cfg(test)]
/// Exact fixtures and baseline transformation checks.
mod tests {
    use super::*;

    /// Verify required signal bins and the distinct per-rank iid signal shape.
    #[test]
    fn fixtures_match_exact_requested_bins() {
        let signals = signals();
        assert!(
            signals
                .iter()
                .take(3)
                .all(|signal| signal.values.len() == 64)
        );
        assert_eq!(signals[3].kind, "iid");
        assert!(signals[3].values.is_empty());
        assert_eq!(
            signals[0]
                .values
                .iter()
                .filter(|&&value| value == 8.0)
                .count(),
            8
        );
        assert_eq!(signals[0].values[27], 0.25);
        assert_eq!(signals[0].values[28], 8.0);
        assert_eq!(signals[0].values[35], 8.0);
        assert_eq!(signals[0].values[36], 0.25);
        assert_eq!(signals[1].values[22..26], [7.0; 4]);
        for (bin, &value) in signals[2].values.iter().enumerate() {
            assert_eq!(value, if bin / 2 % 4 == 1 { 7.5 } else { 0.25 });
        }
    }

    /// Rotation retains cycle edges and chooses the earliest nearest cell.
    #[test]
    fn cycle_rotation_preserves_every_edge_and_chooses_earliest_center() {
        let mut cycle = vec![[0, 0, 0], [1, 0, 0], [1, 1, 0], [0, 1, 0]];
        assert!(is_closed(&cycle));
        rotate_to_center(&mut cycle, 4);
        assert_eq!(cycle[0], [1, 1, 0]);
        assert!(is_closed(&cycle));
        assert!(
            cycle
                .windows(2)
                .all(|pair| metrics::manhattan(pair[0], pair[1]) == 1)
        );
    }
}
