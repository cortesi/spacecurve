//! Controlled comparisons of shapes under dimensional rank transport.
//!
//! Each experiment uses identical source masks and target grids for all three
//! families. Native-rank sampling is explicit because binary and ternary
//! curves cannot share a nontrivial native grid.

use std::{collections::BTreeSet, f64::consts::FRAC_PI_4, fs, path::Path};

use anyhow::{Context, Result, ensure};
use serde::Serialize;
use spacecurve::{curve_from_name, point::Point};

use super::reference;

/// A bounded Cartesian grid, with the first coordinate varying fastest.
#[derive(Clone, Copy, Serialize)]
struct Grid {
    /// Two or three spatial dimensions.
    dimension: usize,
    /// Cells on each axis.
    side: usize,
}

impl Grid {
    /// Number of cells in the grid.
    fn len(self) -> usize {
        self.side.pow(self.dimension as u32)
    }

    /// Decode a flat cell address; unused coordinates remain zero.
    fn point(self, mut address: usize) -> [usize; 3] {
        let mut point = [0; 3];
        for coordinate in point.iter_mut().take(self.dimension) {
            *coordinate = address % self.side;
            address /= self.side;
        }
        point
    }

    /// Enumerate every undirected face-neighbor edge once.
    fn edges(self) -> Vec<(usize, usize)> {
        let mut edges = Vec::new();
        for cell in 0..self.len() {
            let mut stride = 1;
            for coordinate in self.point(cell).iter().take(self.dimension) {
                if coordinate + 1 < self.side {
                    edges.push((cell, cell + stride));
                }
                stride *= self.side;
            }
        }
        edges
    }

    /// Manhattan separation of two cells.
    fn manhattan(self, a: usize, b: usize) -> usize {
        self.point(a)
            .iter()
            .zip(self.point(b))
            .map(|(&a, b)| a.abs_diff(b))
            .sum()
    }

    /// Euclidean separation in cell widths.
    fn distance(self, a: usize, b: usize) -> f64 {
        (self
            .point(a)
            .iter()
            .zip(self.point(b))
            .map(|(&a, b)| a.abs_diff(b).pow(2))
            .sum::<usize>() as f64)
            .sqrt()
    }
}

/// A named option with its visible explanation.
#[derive(Serialize)]
struct Choice {
    /// Stable machine identifier.
    key: &'static str,
    /// Display name.
    label: &'static str,
    /// Interpretation of this choice.
    description: &'static str,
}

/// Native-rank embedding policy, fixed independently of the measured masks.
#[derive(Clone, Copy)]
enum Policy {
    /// Sample the native voxel nearest the common voxel center.
    Centers,
    /// Sample uniformly between the first and last native coordinates.
    Endpoints,
}

impl Policy {
    /// Both policies are reported separately as a sensitivity check.
    const ALL: [Self; 2] = [Self::Centers, Self::Endpoints];

    /// Visible metadata and stable key.
    fn choice(self) -> Choice {
        match self {
            Self::Centers => Choice {
                key: "centers",
                label: "Voxel centers",
                description: "Native coordinate floor((i + 1/2) × native side / common side). Exact ties choose the larger coordinate.",
            },
            Self::Endpoints => Choice {
                key: "endpoints",
                label: "Endpoint coordinates",
                description: "Uniform native coordinates including both endpoints, rounded to the nearest integer. This changes the rank embedding, not the source mask.",
            },
        }
    }

    /// Injective when the native side is at least the common side.
    fn coordinate(self, i: usize, common: usize, native: usize) -> usize {
        match self {
            Self::Centers => (2 * i + 1) * native / (2 * common),
            Self::Endpoints => (i * (native - 1) + (common - 1) / 2) / (common - 1),
        }
    }
}

/// Exact permutation between the common source and target grids.
#[derive(Serialize)]
struct Mapping {
    /// Family and policy identifier.
    key: String,
    /// Curve family.
    family: &'static str,
    /// Coordinate embedding policy.
    policy: &'static str,
    /// Native source side used to obtain ranks.
    native_source_side: usize,
    /// Native target side used to obtain ranks.
    native_target_side: usize,
    /// Whether native source cells were skipped.
    source_sampled: bool,
    /// Whether native target cells were skipped.
    target_sampled: bool,
    /// Fraction of consecutive sampled source ranks that are not face
    /// neighbors.
    source_jump_fraction: f64,
    /// Fraction of consecutive sampled target ranks that are not face
    /// neighbors.
    target_jump_fraction: f64,
    /// Target address indexed by source address.
    source_to_target: Vec<usize>,
}

/// Foreground geometry before transport.
#[derive(Serialize)]
struct RegionSummary {
    /// Number of occupied cells.
    foreground: usize,
    /// Face-connected regions in the rasterized source.
    components: usize,
    /// Fraction of occupied cells in the largest source component.
    largest_component_fraction: f64,
    /// Exposed faces per occupied cell, including the domain boundary.
    boundary_per_cell: f64,
    /// Occupied fraction of the foreground bounding box.
    bbox_fill: f64,
}

/// Exhaustive measurements of a transported binary mask and its source labels.
#[derive(Serialize)]
struct Measurements {
    /// Target components counted separately for each original source region.
    pieces: usize,
    /// Additional pieces beyond the original source component count.
    extra_fragments: usize,
    /// Binary foreground components, allowing different source regions to
    /// touch.
    islands: usize,
    /// Sum of the largest piece of each source region, divided by foreground
    /// mass.
    largest_piece_fraction: f64,
    /// Occupied source face-neighbor edges.
    source_edges: usize,
    /// Source edges that remain target face-neighbor edges.
    retained_edges: usize,
    /// Retained source edges divided by all source edges; absent for no edges.
    retained_edges_fraction: Option<f64>,
    /// Occupied target face-neighbor edges.
    target_edges: usize,
    /// Target edges that were not source edges, divided by all target edges.
    new_neighbor_fraction: Option<f64>,
    /// Distinct original region pairs that touch after transport.
    merged_pairs: usize,
    /// Target edges joining different original source components.
    merged_contact_edges: usize,
    /// R7 95th percentile of source edge lengths after transport, in target
    /// cells.
    p95_edge_distance: Option<f64>,
    /// Exposed target faces per occupied cell; descriptive, not a quality
    /// score.
    boundary_per_cell: f64,
    /// Target foreground bounding-box occupancy; descriptive, not a quality
    /// score.
    bbox_fill: f64,
}

/// One case's results under a mapping.
#[derive(Serialize)]
struct CaseResult {
    /// Mapping key within the current setup.
    mapping: String,
    /// Measurements computed from every occupied cell and edge.
    metrics: Measurements,
}

/// One fixed shape and placement, shared by every family and sampling policy.
#[derive(Serialize)]
struct Case {
    /// Shape and variant identifier.
    key: String,
    /// Shape key.
    shape: &'static str,
    /// Transform key.
    variant: &'static str,
    /// Display label.
    label: String,
    /// Shape description.
    description: &'static str,
    /// Earlier identical mask within this shape; exclude duplicates from
    /// summaries.
    duplicate_of: Option<String>,
    /// Original source face-component labels; zero denotes background.
    labels: Vec<usize>,
    /// Geometry of the rasterized source mask.
    source: RegionSummary,
    /// Results for all mappings.
    results: Vec<CaseResult>,
}

/// One common-grid pair and transfer direction.
#[derive(Serialize)]
struct Setup {
    /// Stable grid and direction identifier.
    key: String,
    /// Display label.
    label: String,
    /// Shared input lattice.
    source: Grid,
    /// Shared output lattice of equal cardinality.
    target: Grid,
    /// All family and policy permutations.
    mappings: Vec<Mapping>,
    /// Complete predetermined shape suite.
    cases: Vec<Case>,
}

/// Standalone browser data, generated entirely from the Rust implementations.
#[derive(Serialize)]
struct Comparison {
    /// Template/data contract version.
    version: u32,
    /// Compared implementations.
    families: Vec<Choice>,
    /// Coordinate sampling choices.
    policies: Vec<Choice>,
    /// Analytic foreground definitions.
    shapes: Vec<Choice>,
    /// Fixed positions and orientations, chosen before measuring results.
    variants: Vec<Choice>,
    /// Separate resolution and direction experiments.
    setups: Vec<Setup>,
}

/// Write an offline comparison and its complete, reproducible JSON data.
///
/// The companion uses the extension `data.json`. Parent directories must exist.
pub fn write(output: &Path) -> Result<()> {
    let data = serde_json::to_string(&build()?)?;
    let template = include_str!("../../assets/shape-comparison.html");
    ensure!(
        template.matches("__SHAPE_DATA__").count() == 1,
        "shape template must contain exactly one data placeholder"
    );
    fs::write(output, template.replace("__SHAPE_DATA__", &data))
        .with_context(|| format!("write {}", output.display()))?;
    let data_path = output.with_extension("data.json");
    fs::write(&data_path, data).with_context(|| format!("write {}", data_path.display()))?;
    Ok(())
}

/// Fixed source shapes. Coordinates are relative to the center of the unit
/// domain.
fn shapes() -> Vec<Choice> {
    vec![
        Choice {
            key: "ball",
            label: "Ball / disk",
            description: "Solid radius-0.25 ball, or disk in 2D.",
        },
        Choice {
            key: "box",
            label: "Box",
            description: "Solid box with half-widths 0.24, 0.16, and 0.20.",
        },
        Choice {
            key: "shell",
            label: "Hollow shell / ring",
            description: "Cells with radius between 0.19 and 0.31. Connectivity alone does not certify that the hole survives.",
        },
        Choice {
            key: "slab",
            label: "Diagonal slab",
            description: "Cells with |y − 0.5 x| ≤ 0.075, |x| ≤ 0.31, and |z| ≤ 0.28 (ignore z in 2D). Perpendicular half-thickness is about 0.0671.",
        },
        Choice {
            key: "tube",
            label: "Diagonal tube",
            description: "Radius-0.09 capsule around a centered segment of length 0.60, directed along normalized (1, 0.7, 0.55), or (1, 0.7) in 2D.",
        },
        Choice {
            key: "dumbbell",
            label: "Thin bridge",
            description: "Two radius-0.14 balls at x = ±0.19, joined by a radius-0.07 bridge. Rasterization can break the bridge; source components are measured.",
        },
        Choice {
            key: "twins",
            label: "Separate blobs",
            description: "Two disjoint radius-0.13 balls at x = ±0.21. Contacts between their source labels expose false merges.",
        },
    ]
}

/// Predetermined translations and rotations; duplicate raster masks are marked.
fn variants() -> Vec<Choice> {
    vec![
        Choice {
            key: "center",
            label: "Centered",
            description: "No translation or rotation.",
        },
        Choice {
            key: "offset-a",
            label: "Offset A",
            description: "Translate by (−0.12, −0.08, +0.06); ignore z in 2D.",
        },
        Choice {
            key: "offset-b",
            label: "Offset B",
            description: "Translate by (+0.13, +0.07, −0.09); ignore z in 2D.",
        },
        Choice {
            key: "offset-c",
            label: "Offset C",
            description: "Translate by (−0.06, +0.13, −0.12); ignore z in 2D.",
        },
        Choice {
            key: "cycle",
            label: "Axis rotation",
            description: "Cycle the three axes in 3D; rotate 90° in 2D.",
        },
        Choice {
            key: "tilt-a",
            label: "Tilt XY 45°",
            description: "Rotate the shape 45° in the xy plane.",
        },
        Choice {
            key: "tilt-b",
            label: "Tilt YZ / XY",
            description: "Rotate 45° in the yz plane in 3D, or 135° in the xy plane in 2D.",
        },
    ]
}

/// Generate the whole declared suite, including both directions and policies.
fn build() -> Result<Comparison> {
    let families = vec![
        Choice {
            key: "loom",
            label: "Loom",
            description: "The project's address-sensitive ternary curve with balanced axis roles.",
        },
        Choice {
            key: "hilbert",
            label: "Hilbert",
            description: "The project's specialized 2D and generic N-D Hilbert implementations; this does not compare every Hilbert variant.",
        },
        Choice {
            key: "meurthe",
            label: "Meurthe",
            description: "Published ternary Meurthe construction from Haverkort, section 6, implemented by the atlas reference code.",
        },
    ];
    let shapes = shapes();
    let variants = variants();
    let mut setups = Vec::new();
    for a in [3usize, 4, 5] {
        let cube = Grid {
            dimension: 3,
            side: a.pow(2),
        };
        let square = Grid {
            dimension: 2,
            side: a.pow(3),
        };
        for (source, target) in [(cube, square), (square, cube)] {
            let mut mappings = Vec::new();
            for family in &families {
                for policy in Policy::ALL {
                    mappings.push(mapping(family.key, source, target, policy)?);
                }
            }
            let source_edges = source.edges();
            let target_edges = target.edges();
            let mut cases: Vec<Case> = Vec::new();
            for shape in &shapes {
                for variant in &variants {
                    let mask = rasterize(source, shape.key, variant.key);
                    let (labels, sizes) = components(&mask, source, false);
                    ensure!(
                        !sizes.is_empty(),
                        "empty shape {} / {}",
                        shape.key,
                        variant.key
                    );
                    let duplicate_of = cases
                        .iter()
                        .find(|case| case.shape == shape.key && case.labels == labels)
                        .map(|case| case.key.clone());
                    let results = mappings
                        .iter()
                        .map(|mapping| CaseResult {
                            mapping: mapping.key.clone(),
                            metrics: measure(
                                &labels,
                                source,
                                target,
                                mapping,
                                &source_edges,
                                &target_edges,
                            ),
                        })
                        .collect();
                    let foreground = sizes.iter().sum();
                    let (boundary_per_cell, bbox_fill) = geometry(&labels, source, &source_edges);
                    cases.push(Case {
                        key: format!("{}-{}", shape.key, variant.key),
                        shape: shape.key,
                        variant: variant.key,
                        label: format!("{} · {}", shape.label, variant.label),
                        description: shape.description,
                        duplicate_of,
                        labels,
                        source: RegionSummary {
                            foreground,
                            components: sizes.len(),
                            largest_component_fraction: *sizes.iter().max().unwrap() as f64
                                / foreground as f64,
                            boundary_per_cell,
                            bbox_fill,
                        },
                        results,
                    });
                }
            }
            setups.push(Setup {
                key: format!("a{a}-{}to{}", source.dimension, target.dimension),
                label: format!(
                    "{}{} → {}{} · {} cells",
                    source.side,
                    if source.dimension == 3 { "³" } else { "²" },
                    target.side,
                    if target.dimension == 3 { "³" } else { "²" },
                    source.len()
                ),
                source,
                target,
                mappings,
                cases,
            });
        }
    }
    Ok(Comparison {
        version: 1,
        families,
        policies: Policy::ALL.into_iter().map(Policy::choice).collect(),
        shapes,
        variants,
        setups,
    })
}

/// Return sampled cells in native-rank order, and the native grid side.
fn order(family: &str, grid: Grid, policy: Policy) -> Result<(Vec<usize>, usize)> {
    let base = if family == "hilbert" { 2 } else { 3 };
    let mut native_side = 1usize;
    let mut depth = 0;
    while native_side < grid.side {
        native_side *= base;
        depth += 1;
    }
    let reference_ranks = if family == "meurthe" {
        let points = reference::Family::Meurthe.points(grid.dimension as u32, depth);
        let mut ranks = vec![0u64; points.len()];
        for (rank, point) in points.iter().enumerate() {
            ranks[super::address(point, native_side)] = rank as u64;
        }
        Some(ranks)
    } else {
        None
    };
    let curve = if family == "meurthe" {
        None
    } else {
        Some(curve_from_name(
            family,
            grid.dimension as u32,
            native_side as u32,
        )?)
    };
    let mut samples = Vec::with_capacity(grid.len());
    let mut point = Point::new(vec![0; grid.dimension]);
    for cell in 0..grid.len() {
        for (slot, coordinate) in grid.point(cell).iter().take(grid.dimension).enumerate() {
            point.0[slot] = policy.coordinate(*coordinate, grid.side, native_side) as u32;
        }
        let rank = if let Some(curve) = &curve {
            curve.index(&point)
        } else {
            reference_ranks.as_ref().unwrap()[super::address(point.as_slice(), native_side)]
        };
        samples.push((rank, cell));
    }
    samples.sort_unstable();
    ensure!(
        samples.windows(2).all(|pair| pair[0].0 < pair[1].0),
        "embedding produced duplicate ranks"
    );
    Ok((
        samples.into_iter().map(|(_, cell)| cell).collect(),
        native_side,
    ))
}

/// Pair identical ordinal ranks and report the sampling's jump rates.
fn mapping(family: &'static str, source: Grid, target: Grid, policy: Policy) -> Result<Mapping> {
    ensure!(
        source.len() == target.len(),
        "source and target cardinalities differ"
    );
    let (source_order, native_source_side) = order(family, source, policy)?;
    let (target_order, native_target_side) = order(family, target, policy)?;
    let jumps = |order: &[usize], grid: Grid| {
        order
            .windows(2)
            .filter(|pair| grid.manhattan(pair[0], pair[1]) != 1)
            .count() as f64
            / (order.len() - 1) as f64
    };
    let mut source_to_target = vec![0; source.len()];
    for (&source, &target) in source_order.iter().zip(&target_order) {
        source_to_target[source] = target;
    }
    Ok(Mapping {
        key: format!("{family}-{}", policy.choice().key),
        family,
        policy: policy.choice().key,
        native_source_side,
        native_target_side,
        source_sampled: source.side != native_source_side,
        target_sampled: target.side != native_target_side,
        source_jump_fraction: jumps(&source_order, source),
        target_jump_fraction: jumps(&target_order, target),
        source_to_target,
    })
}

/// Evaluate analytic masks at common voxel centers, independent of curve ranks.
fn rasterize(grid: Grid, shape: &str, variant: &str) -> Vec<usize> {
    (0..grid.len())
        .map(|cell| {
            let mut p = [0.0; 3];
            for (axis, &value) in grid.point(cell).iter().take(grid.dimension).enumerate() {
                // Subtract exact integers before division. Subtracting 0.5
                // afterwards can include only one side of a closed boundary.
                p[axis] = ((2 * value + 1) as f64 - grid.side as f64) / (2 * grid.side) as f64;
            }
            let shift = match variant {
                "offset-a" => [-0.12, -0.08, 0.06],
                "offset-b" => [0.13, 0.07, -0.09],
                "offset-c" => [-0.06, 0.13, -0.12],
                _ => [0.0; 3],
            };
            for axis in 0..grid.dimension {
                p[axis] -= shift[axis];
            }
            let rotate = |p: &mut [f64; 3], a: usize, b: usize, angle: f64| {
                let (sin, cos) = angle.sin_cos();
                (p[a], p[b]) = (cos * p[a] + sin * p[b], -sin * p[a] + cos * p[b]);
            };
            match variant {
                "cycle" if grid.dimension == 3 => p.rotate_left(1),
                "cycle" => (p[0], p[1]) = (p[1], -p[0]),
                "tilt-a" => rotate(&mut p, 0, 1, FRAC_PI_4),
                "tilt-b" if grid.dimension == 3 => rotate(&mut p, 1, 2, FRAC_PI_4),
                "tilt-b" => rotate(&mut p, 0, 1, 3.0 * FRAC_PI_4),
                _ => {}
            }
            let radius2: f64 = p.iter().map(|x| x * x).sum();
            let ball = |center: f64, radius: f64| {
                (p[0] - center).powi(2) + p[1].powi(2) + p[2].powi(2) <= radius * radius
            };
            let inside = match shape {
                "ball" => radius2 <= 0.25f64.powi(2),
                "box" => p[0].abs() <= 0.24 && p[1].abs() <= 0.16 && p[2].abs() <= 0.20,
                "shell" => (0.19f64.powi(2)..=0.31f64.powi(2)).contains(&radius2),
                "slab" => {
                    (p[1] - 0.5 * p[0]).abs() <= 0.075 && p[0].abs() <= 0.31 && p[2].abs() <= 0.28
                }
                "tube" => {
                    let mut direction: [f64; 3] =
                        [1.0, 0.7, if grid.dimension == 3 { 0.55 } else { 0.0 }];
                    let norm = direction.iter().map(|v| v * v).sum::<f64>().sqrt();
                    for value in &mut direction {
                        *value /= norm;
                    }
                    let projection = p
                        .iter()
                        .zip(direction)
                        .map(|(p, v)| p * v)
                        .sum::<f64>()
                        .clamp(-0.30, 0.30);
                    p.iter()
                        .zip(direction)
                        .map(|(p, v)| (p - projection * v).powi(2))
                        .sum::<f64>()
                        <= 0.09f64.powi(2)
                }
                "dumbbell" => {
                    ball(-0.19, 0.14)
                        || ball(0.19, 0.14)
                        || (p[0].abs() <= 0.19 && p[1].powi(2) + p[2].powi(2) <= 0.07f64.powi(2))
                }
                "twins" => ball(-0.21, 0.13) || ball(0.21, 0.13),
                _ => unreachable!("fixed shape list"),
            };
            usize::from(inside)
        })
        .collect()
}

/// Label face-connected foreground; optionally forbid crossing source labels.
fn components(labels: &[usize], grid: Grid, respect_labels: bool) -> (Vec<usize>, Vec<usize>) {
    let mut output = vec![0; labels.len()];
    let mut sizes = Vec::new();
    let mut stack = Vec::new();
    for seed in 0..labels.len() {
        if labels[seed] == 0 || output[seed] != 0 {
            continue;
        }
        let id = sizes.len() + 1;
        output[seed] = id;
        stack.push(seed);
        let mut size = 0;
        while let Some(cell) = stack.pop() {
            size += 1;
            let mut stride = 1;
            for &coordinate in grid.point(cell).iter().take(grid.dimension) {
                for other in [
                    (coordinate > 0).then(|| cell - stride),
                    (coordinate + 1 < grid.side).then(|| cell + stride),
                ]
                .into_iter()
                .flatten()
                {
                    if output[other] == 0
                        && labels[other] != 0
                        && (!respect_labels || labels[other] == labels[cell])
                    {
                        output[other] = id;
                        stack.push(other);
                    }
                }
                stride *= grid.side;
            }
        }
        sizes.push(size);
    }
    (output, sizes)
}

/// Exposed-face density and bounding-box occupancy for a nonempty mask.
fn geometry(labels: &[usize], grid: Grid, edges: &[(usize, usize)]) -> (f64, f64) {
    let foreground = labels.iter().filter(|&&label| label != 0).count();
    let internal = edges
        .iter()
        .filter(|&&(a, b)| labels[a] != 0 && labels[b] != 0)
        .count();
    let boundary = 2 * grid.dimension * foreground - 2 * internal;
    let mut low = [grid.side; 3];
    let mut high = [0; 3];
    for (cell, &label) in labels.iter().enumerate() {
        if label == 0 {
            continue;
        }
        for (axis, &coordinate) in grid.point(cell).iter().take(grid.dimension).enumerate() {
            low[axis] = low[axis].min(coordinate);
            high[axis] = high[axis].max(coordinate);
        }
    }
    let volume: usize = (0..grid.dimension)
        .map(|axis| high[axis] - low[axis] + 1)
        .product();
    (
        boundary as f64 / foreground as f64,
        foreground as f64 / volume as f64,
    )
}

/// Measure all components and foreground face edges under an exact permutation.
fn measure(
    labels: &[usize],
    source: Grid,
    target: Grid,
    mapping: &Mapping,
    source_edges: &[(usize, usize)],
    target_edges: &[(usize, usize)],
) -> Measurements {
    let count = labels.iter().filter(|&&label| label != 0).count();
    let regions = *labels.iter().max().unwrap();
    let mut target_labels = vec![0; labels.len()];
    let mut inverse = vec![0; labels.len()];
    for (cell, &destination) in mapping.source_to_target.iter().enumerate() {
        target_labels[destination] = labels[cell];
        inverse[destination] = cell;
    }
    let (piece_ids, sizes) = components(&target_labels, target, true);
    let (_, islands) = components(&target_labels, target, false);
    let mut largest = vec![0; regions + 1];
    for (cell, &label) in target_labels.iter().enumerate() {
        if label != 0 {
            largest[label] = largest[label].max(sizes[piece_ids[cell] - 1]);
        }
    }
    let mut distances = Vec::new();
    let mut retained = 0;
    for &(a, b) in source_edges {
        if labels[a] == 0 || labels[b] == 0 {
            continue;
        }
        let (a, b) = (mapping.source_to_target[a], mapping.source_to_target[b]);
        retained += usize::from(target.manhattan(a, b) == 1);
        distances.push(target.distance(a, b));
    }
    distances.sort_unstable_by(f64::total_cmp);
    let percentile = if distances.is_empty() {
        None
    } else {
        let position = (distances.len() - 1) as f64 * 0.95;
        let low = position.floor() as usize;
        let high = position.ceil() as usize;
        Some(distances[low] + (distances[high] - distances[low]) * position.fract())
    };
    let mut contacts = BTreeSet::new();
    let mut contact_edges = 0;
    let mut new_neighbors = 0;
    let mut edge_count = 0;
    for &(a, b) in target_edges {
        let (label_a, label_b) = (target_labels[a], target_labels[b]);
        if label_a == 0 || label_b == 0 {
            continue;
        }
        edge_count += 1;
        new_neighbors += usize::from(source.manhattan(inverse[a], inverse[b]) != 1);
        if label_a != label_b {
            contacts.insert((label_a.min(label_b), label_a.max(label_b)));
            contact_edges += 1;
        }
    }
    let (boundary_per_cell, bbox_fill) = geometry(&target_labels, target, target_edges);
    Measurements {
        pieces: sizes.len(),
        extra_fragments: sizes.len() - regions,
        islands: islands.len(),
        largest_piece_fraction: largest.iter().sum::<usize>() as f64 / count as f64,
        source_edges: distances.len(),
        retained_edges: retained,
        retained_edges_fraction: (!distances.is_empty())
            .then(|| retained as f64 / distances.len() as f64),
        target_edges: edge_count,
        new_neighbor_fraction: (edge_count != 0).then(|| new_neighbors as f64 / edge_count as f64),
        merged_pairs: contacts.len(),
        merged_contact_edges: contact_edges,
        p95_edge_distance: percentile,
        boundary_per_cell,
        bbox_fill,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Small hand-specified permutations for component and edge fixtures.
    fn fixture_mapping(cells: Vec<usize>) -> Mapping {
        Mapping {
            key: "fixture".into(),
            family: "fixture",
            policy: "fixture",
            native_source_side: 3,
            native_target_side: 3,
            source_sampled: false,
            target_sampled: false,
            source_jump_fraction: 0.0,
            target_jump_fraction: 0.0,
            source_to_target: cells,
        }
    }

    #[test]
    fn closed_box_boundaries_are_symmetric_and_rotate_exactly() {
        for (dimension, side, expected) in [(3, 25, 13 * 9 * 11), (2, 125, 61 * 41)] {
            let grid = Grid { dimension, side };
            let mask = rasterize(grid, "box", "center");
            assert_eq!(mask.iter().sum::<usize>(), expected);
            for (cell, &value) in mask.iter().enumerate() {
                let point = grid.point(cell);
                let mut stride = 1;
                for &coordinate in point.iter().take(dimension) {
                    let reflected = cell - coordinate * stride + (side - 1 - coordinate) * stride;
                    assert_eq!(value, mask[reflected]);
                    stride *= side;
                }
            }
            if dimension == 2 {
                let rotated = rasterize(grid, "box", "cycle");
                assert_eq!(rotated.iter().sum::<usize>(), expected);
                for (cell, &value) in rotated.iter().enumerate() {
                    let [x, y, _] = grid.point(cell);
                    assert_eq!(value, mask[y + (side - 1 - x) * side]);
                }
            }
        }
    }

    #[test]
    fn sampling_is_injective_and_native_orders_are_unchanged() -> Result<()> {
        for policy in Policy::ALL {
            for common in [9, 16, 25, 27, 64, 125] {
                for native in [128, 243] {
                    let coordinates: Vec<_> = (0..common)
                        .map(|i| policy.coordinate(i, common, native))
                        .collect();
                    assert!(coordinates.windows(2).all(|pair| pair[0] < pair[1]));
                    assert!(coordinates.iter().all(|&c| c < native));
                }
                assert!((0..common).all(|i| policy.coordinate(i, common, common) == i));
            }
            for (family, side) in [("loom", 9), ("hilbert", 8), ("meurthe", 9)] {
                let grid = Grid { dimension: 3, side };
                let (cells, native) = order(family, grid, policy)?;
                assert_eq!(native, side);
                assert!(
                    cells
                        .windows(2)
                        .all(|pair| grid.manhattan(pair[0], pair[1]) == 1)
                );
                let unique: BTreeSet<_> = cells.into_iter().collect();
                assert_eq!(unique.len(), grid.len());
            }
        }
        Ok(())
    }

    #[test]
    fn transfers_are_permutations_and_reverse_exactly() -> Result<()> {
        let source = Grid {
            dimension: 3,
            side: 9,
        };
        let target = Grid {
            dimension: 2,
            side: 27,
        };
        for family in ["loom", "hilbert", "meurthe"] {
            for policy in Policy::ALL {
                let forward = mapping(family, source, target, policy)?;
                let reverse = mapping(family, target, source, policy)?;
                for (cell, &mapped) in forward.source_to_target.iter().enumerate() {
                    assert_eq!(reverse.source_to_target[mapped], cell);
                }
                if family != "hilbert" {
                    assert_eq!(forward.source_jump_fraction, 0.0);
                    assert_eq!(forward.target_jump_fraction, 0.0);
                }
            }
        }
        Ok(())
    }

    #[test]
    fn metrics_distinguish_splits_merges_and_missing_edges() {
        let grid = Grid {
            dimension: 2,
            side: 3,
        };
        let edges = grid.edges();
        // Two connected cells split to opposite corners.
        let labels = [1, 1, 0, 0, 0, 0, 0, 0, 0];
        let mut permutation: Vec<_> = (0..9).collect();
        permutation.swap(1, 8);
        let split = measure(
            &labels,
            grid,
            grid,
            &fixture_mapping(permutation),
            &edges,
            &edges,
        );
        assert_eq!(split.extra_fragments, 1);
        assert_eq!(split.islands, 2);
        assert_eq!(split.largest_piece_fraction, 0.5);
        assert_eq!(split.retained_edges_fraction, Some(0.0));
        assert_eq!(split.new_neighbor_fraction, None);
        assert_eq!(split.p95_edge_distance, Some(8.0f64.sqrt()));
        // Two separate singleton regions become neighbors without splitting.
        let labels = [1, 0, 2, 0, 0, 0, 0, 0, 0];
        let mut permutation: Vec<_> = (0..9).collect();
        permutation.swap(1, 2);
        let merged = measure(
            &labels,
            grid,
            grid,
            &fixture_mapping(permutation),
            &edges,
            &edges,
        );
        assert_eq!(merged.pieces, 2);
        assert_eq!(merged.extra_fragments, 0);
        assert_eq!(merged.islands, 1);
        assert_eq!(merged.largest_piece_fraction, 1.0);
        assert_eq!(merged.merged_pairs, 1);
        assert_eq!(merged.merged_contact_edges, 1);
        assert_eq!(merged.retained_edges_fraction, None);
        assert_eq!(merged.new_neighbor_fraction, Some(1.0));
        assert_eq!(merged.p95_edge_distance, None);
    }

    #[test]
    fn percentile_interpolates_between_distinct_transported_edges() {
        let grid = Grid {
            dimension: 2,
            side: 3,
        };
        let edges = grid.edges();
        // The L-shaped source has two edges. Moving its last cell creates
        // target edge lengths 1 and sqrt(5), with a two-cell largest piece.
        let labels = [1, 1, 0, 0, 1, 0, 0, 0, 0];
        let mut permutation: Vec<_> = (0..9).collect();
        permutation.swap(4, 8);
        let metrics = measure(
            &labels,
            grid,
            grid,
            &fixture_mapping(permutation),
            &edges,
            &edges,
        );
        assert_eq!(metrics.retained_edges_fraction, Some(0.5));
        assert_eq!(metrics.largest_piece_fraction, 2.0 / 3.0);
        let expected = 1.0 + 0.95 * (5.0f64.sqrt() - 1.0);
        assert!((metrics.p95_edge_distance.unwrap() - expected).abs() < 1e-12);
    }

    #[test]
    fn identity_and_solid_grids_have_exact_geometry() {
        for (dimension, side, boundary_per_cell) in [(2, 3, 12.0 / 9.0), (3, 2, 3.0)] {
            let grid = Grid { dimension, side };
            let edges = grid.edges();
            let labels = vec![1; grid.len()];
            let metrics = measure(
                &labels,
                grid,
                grid,
                &fixture_mapping((0..grid.len()).collect()),
                &edges,
                &edges,
            );
            assert_eq!(metrics.source_edges, 12);
            assert_eq!(metrics.retained_edges, 12);
            assert_eq!(metrics.retained_edges_fraction, Some(1.0));
            assert_eq!(metrics.new_neighbor_fraction, Some(0.0));
            assert_eq!(metrics.largest_piece_fraction, 1.0);
            assert_eq!(metrics.extra_fragments, 0);
            assert_eq!(metrics.bbox_fill, 1.0);
            assert_eq!(metrics.boundary_per_cell, boundary_per_cell);
        }
    }
}
