# Loom

Loom is an address-sensitive, axis-balanced space-filling curve developed in
this project. It visits a ternary grid through opposite-corner connections.
Within each root-aligned block of *d* recursion levels, every physical axis
takes the fastest traversal role exactly once, on every branch of the recursion.
The child address selects among axes that have not yet had their turn.

[Open the interactive atlas](loom/atlas.html). It includes 2D and rotatable 3D
paths, linked dimensional transfers, 4D/6D parallel-coordinate views, analytic
fields, and measured comparisons. Every coordinate comes from Rust. The HTML
works offline and can export a path as PNG.

[Compare shape preservation with Hilbert and Meurthe](shape-comparison.md).
The comparison uses identical masks and sample counts, with explicit sampling
policies, connected-region measurements, and examples of advantages and losses.

![The Loom curve in the atlas](loom/curve-preview.jpg)

The contribution is this specific scheduling rule and its finite-depth balance
guarantee. Rotating Peano cells, dimension reduction through curve ranks, and
opposite-corner gates are established techniques. We verified that Loom differs
from the related constructions listed below. Exhaustive worldwide priority is
not established; treat the name and novelty claim as a research proposal.

## Try it

```sh
cargo run -p scurve -- map -d 27 -s 1200 loom /tmp/loom.png
cargo run -p scurve -- evals --curves loom --json nns --size 27 --dim 3
cargo run -p spacecurve --example loom
cargo run -p scurve -- loom-atlas docs/loom/atlas.html
cargo run --release -p scurve -- allrgb loom docs/loom/allrgb.png
cargo run -p scurve -- gui
```

The last command opens the existing viewer; select `loom` in either pane.
Its size controls switch to powers of three. The atlas command also writes
`docs/loom/atlas.metrics.json`, with exhaustive measurements and method labels.
Regenerate it after changing the curve or the HTML template.

In Rust:

```rust
use spacecurve::{SpaceCurve, curves::loom::Loom};

let volume = Loom::<u32, u64>::from_dimensions(3, 9)?;
let image = Loom::<u32, u64>::from_dimensions(2, 27)?;
let sample = volume.point(243);
let pixel = volume.regrid(&sample, &image)?;
assert_eq!(image.regrid(&pixel, &volume)?, sample);
```

`curve_from_name("loom", dimension, side)` also works. A side must be `3^k`,
including one. Coordinates and indices support the library's `u32`, `u64`, and
`u128` types. The entire cell count must fit the selected index type. One
dimension reduces to the identity ordering.

## The construction

Let `d` be the dimension, `k` the order, `s = 3^k` the grid side, and `B = 3^d`
the number of children in each cube. Decompose a rank into `k` base-`B` digits,
most significant first. Each digit selects one child cube.

A recursive frame holds:

1. A permutation of physical axes, fastest first.
2. A reflection bit for each physical axis.
3. A bit recording whether each axis has been fastest in the current cycle.

Initially the axes are `[0, 1, ..., d-1]`, with no reflections or used axes.
The following operations use local axis slots `j = 0, ..., d-1`.

### Place and connect a child

Write the child rank `r` in ternary, with least significant trit first:

\[
r = \sum_{j=0}^{d-1} q_j 3^j, \qquad q_j \in \{0,1,2\}.
\]

Its local grid coordinate and entry reflection are

\[
z_j =
\begin{cases}
q_j & \sum_{h>j}q_h \text{ is even},\\
2-q_j & \sum_{h>j}q_h \text{ is odd},
\end{cases}
\qquad
m_j = \left(\sum_{h\ne j}q_h\right)\bmod 2.
\]

Apply the parent's signed axis permutation to place the child. Compose its
reflection bits with `m`. The child's entry and exit gates are opposite
corners, so any permutation of its internal axes preserves those gates.

### Schedule the next frame

Mark the current fastest physical axis as used. If every axis is used, clear
all used bits. Stable-sort the axes by

\[
(\text{used bit},\;q_j).
\]

False precedes true; smaller trits precede larger trits; exact ties retain the
parent's order. Reflection bits and used bits travel with their physical axes.
This last rule is essential: sorting coordinates without their frame state
would break the curve.

An unused axis always wins. Thus each cycle uses every axis exactly once.
Addresses change the order within later cycles and, for `d >= 3`, within the
first cycle too. The first 2D cycle is fixed, so Loom equals Coil through order
two; use order three or higher to see the distinction.

The construction has `d` phases. Grouping `d` levels yields a self-similar
construction with subdivision factor `3^d` per spatial axis. It is not an
unbounded-memory or non-self-similar curve.

### Decode and invert

`point(rank)` reads one base-`B` digit per level, places the child, and advances
the frame. `index(point)` reads coordinate trits in the same frame, undoes the
reflections and ternary Gray transform, and recovers the base-`B` digit. Both
then perform the same deterministic scheduling step.

Each query takes `O(k d log d)` time and `O(d)` working space. There is no
precomputed path or exponential lookup table. The code uses inline storage
through eight dimensions. The atlas intentionally enumerates small grids for
display; this is not a requirement of the curve implementation.

## Why this is a space-filling curve

These arguments apply to the infinite construction. The tests check finite
approximations and the integer implementation separately.

**Bijection on each finite grid.** The reflected ternary kernel bijects its
`B` ranks and child cubes. Signed axis permutations are bijections. Induction
on `k` gives exactly one visit to every cell. Reading those operations in
reverse proves the integer inverse.

**Face adjacency and gate agreement.** When `r` increases by one, the ternary
reflected traversal changes exactly one coordinate `z_a` by a unit step.
The gate bit `m_a` stays unchanged; every other gate bit flips. In local cell
coordinates the exit `z + (1-m)` therefore equals the next entry `z' + m'`.
The child's permutation cannot alter its two opposite gates. Induction gives
unit Manhattan steps between every pair of consecutive finite ranks. The path
starts at the all-zero corner and ends at the opposite corner. It is open.

**A continuous, onto limit.** Associate each length-`B^-k` parameter interval
with its level-`k` cube. Nested cubes shrink to a single point. Their gate
agreement makes the definition consistent at parameter boundaries. Every
point of the unit cube has a nested sequence of containing cubes, which
provides a parameter reaching that point.

More quantitatively, for `delta = |t-u| > 0`, choose `k` with
`B^-(k+1) < delta <= B^-k`. The two parameters occupy the same or neighboring
level-`k` intervals. Their cubes are the same or face-adjacent and have combined
Euclidean diameter at most `sqrt(d+3) / 3^k`. Hence

\[
\|F_d(t)-F_d(u)\|_2 \le 3\sqrt{d+3}\,|t-u|^{1/d}.
\]

This non-sharp Hölder bound proves continuity. It is not a claim that Loom has
better locality constants than Hilbert or other curves.

**Uniform measure.** A uniform parameter assigns equal mass to each grid cell
at every depth. The uniform cell-center distributions converge to volume
measure, and their maps converge uniformly to the curve. Therefore the limit
pushes uniform interval measure to uniform volume measure.

**Finite-depth axis balance.** In any prefix of the recursion, the counts of
fastest-axis assignments differ by at most one. They are all equal after each
root-aligned block of `d` levels. Arbitrary sliding windows need not balance:
the valid 2D fastest-axis sequence `0,1,1,0` contains a repeated middle axis.

The limit is a continuous surjection, **not a continuous bijection**. Boundary
points can have multiple parameter values. The finite paths have no repeated
vertices; that does not make the infinite curve injective.

## Moving data between dimensions

For finite grids of equal length, define

\[
T_{d\to e}(p) = P_{e,l}\bigl(I_{d,k}(p)\bigr),
\qquad dk=el.
\]

`P` is `point` and `I` is `index`. This is an exact permutation of cells:
there are no collisions, interpolation, or missing samples, and reversing the
two grids gives its exact inverse. The checked `regrid` method rejects unequal
lengths and malformed source points.

| Source | Destination | Samples |
| --- | --- | ---: |
| 3D, `9^3` | 2D, `27^2` | 729 |
| 2D, `27^2` | 3D, `9^3` | 729 |
| 4D, `9^4` | 2D, `81^2` | 6,561 |
| 6D, `3^6` | 2D, `27^2` or 3D, `9^3` | 729 |

More generally, source and destination cubes correspond exactly at synchronized
refinement depths `d*a = e*b`: both occupy the same contiguous rank block.
For arbitrary `d` and `e`, equal-size hypercubes can require large grids. The
smallest nontrivial common rank exponent is `lcm(d,e)`.

The atlas colors each source sample once, then carries that value to the same
rank in the target. Hover or pin a sample to inspect both coordinate vectors.
For more than three dimensions, parallel coordinates show every axis; they are
not a geometric projection. Scalar fields use all source coordinates. RGB
uses the first three coordinates and is labeled accordingly.

![A source volume carried into a 2D image](loom/transfer-preview.jpg)

A [PNG of the 2D curve](loom/curve.png) is also included for use outside the
interactive atlas.

The [full RGB image](loom/allrgb.png) contains all 16,777,216 RGB colors exactly
once in 4096×4096 pixels. Its [verification record](loom/allrgb.json) includes
the image hash and an independent, exhaustive count of the decoded colors.
The `allrgb` command embeds the pixel grid uniformly in a native 6561² Loom
grid and the RGB cube in a native 729³ Loom grid. It rounds to the nearest
coordinates with both endpoints included, sorts each set by native curve rank,
and pairs equal positions in the two sorted sets. This preserves every pixel
and color. Sampled steps need not remain face-adjacent.

There are unavoidable limits:

- Nearby ranks stay spatially close; arbitrary spatial neighbors can have
  distant ranks. Exact cell regridding does not preserve every neighborhood.
- This is not an isometric embedding, a continuous inverse of a space-filling
  curve, or a general homeomorphism between different-dimensional cubes.
- Loom does not inherit Peano/Meurthe facet consistency. Restricting a 3D Loom
  curve to a face need not reproduce a 2D Loom curve.
- Axis-role balance is not physical step isotropy, equal coverage of all
  orientations, or an optimality result for visualization.
- Rectangular grids, non-ternary sides, and irregular point clouds need a
  separate quantization or sampling policy, such as the uniform sampling used
  by `allrgb` above.

## Prior art and the novelty boundary

The relevant predecessors are unusually rich. Haverkort gives Peano, Coil,
Half-coil, and Meurthe constructions in arbitrary dimensions, including the
child permutations used here as reference implementations.
[Sixteen space-filling curves, section 6](https://arxiv.org/abs/1711.04473).

Jaffer develops generic opposite-corner recurrences and cyclic axis precession
for improved isotropy, plus dimensional-reduction measurements. Those ideas
are prior art, including the general freedom to rotate diagonal-gated cells.
[Recurrence for Pandimensional Space-Filling Functions, sections 9 and 11](https://arxiv.org/html/1402.1807v11).

Haverkort's harmonious Hilbert and generalized Meurthe families have specific
interdimensional and orientation properties. Loom does not claim those
properties merely because it supports rank-based transfers.
[Harmonious Hilbert curves](https://arxiv.org/abs/1211.0175).

Data-adaptive curves can instead optimize traversal for observed values.
Loom's ordering is deterministic and independent of the data values; the
atlas uses analytic fields to inspect distortion, without claiming to optimize
their features. [Zhou et al., Data-Driven Space-Filling Curves](https://arxiv.org/abs/2009.06309).

The implemented distinction check compares all points of 2D order three and
3D order two against Peano, Coil, Half-coil, Meurthe, and both Jaffer cyclic
variants. It tries every signed coordinate permutation and traversal reversal.
None matches Loom. A second check shows that the first order-two child of the
2D order-three curve is not a transformed or reversed copy of the order-two
root curve. Thus Loom is not a single-rule scale-three Peano curve in disguise.
Grouping multiple levels is still possible, as described above.

These checks establish non-equivalence to the named reference rules and a
structural distinction at scale three. They cannot exclude every construction
ever published, every larger substitution system, or every alternative name.

## Validation and measurements

The Rust tests exhaust grids through 2D order four, 3D order three, 4D/5D order
two, and 6D/8D order one. They check coverage, bounds, inverse lookup, unit-step
adjacency, endpoints, nesting, and equal-cardinality transfer round trips.
Separate checks cover independently derived coordinate fixtures, all reachable
scheduling states through two cycles in 2D–4D, singleton grids, invalid shapes,
overflow rejection, and indices beyond 64 bits.

The atlas measures every undirected face-neighbor edge; it uses no sampling.
Rank-gap statistics describe the curve's linearization. Transfer statistics
describe actual target Euclidean separations in **target cell widths** and
the fraction of source face neighbors that remain face neighbors. Percentiles
use R7 linear interpolation. The equal-grid transfer comparison uses `9^3`
source cells and `27^2` target cells for every ternary family.

Hilbert and Morton use binary grids. Their sizes are displayed, and normalized
rank gaps do not make these unequal-resolution comparisons controlled trials.
Use the same-grid ternary tables to assess the specific scheduling rule.
The results characterize these finite grids, not a universal ranking or
performance on arbitrary scientific datasets.

For example, the checked-in atlas gives the following exhaustive results on
the same `27 × 27` grid:

| Construction | Mean neighbor rank gap | 95th percentile | Maximum |
| --- | ---: | ---: | ---: |
| Loom | 15.36 | 43 | 441 |
| Peano | 16.74 | 95 | 365 |
| Coil | 15.09 | 49 | 437 |
| Meurthe | 14.80 | 45 | 405 |

Loom improves the 95th percentile in this comparison, but has a larger maximum
gap. Meurthe has the smallest mean. In the `9^3 → 27^2` transfer, Loom retains
59.8% of source face neighbors, compared with 63.0% for Peano and Coil and
58.2% for Meurthe. Its mean target distance is 3.00 cell widths and its 95th
percentile is 13.00. These tradeoffs are visible in the linked sample views.
The [machine-readable measurements](loom/atlas.metrics.json) include every
family, both transfer directions, and the larger grids.

The implementation is in `crates/spacecurve/src/curves/loom.rs`, with the
traversal that it shares with the Peano families in
`crates/spacecurve/src/curves/ternary.rs`. The atlas and
independent published reference constructions are in `crates/scurve/src/atlas/`.
The editable HTML template is `crates/scurve/assets/loom-atlas.html`.

```sh
ncode test
ncode tidy --check
ncode api --check
```

Acceptance on 20 October 2026: `ncode test` passed 177 tests, with one existing
test skipped (`rb8022`); `ncode tidy --check` passed (`r45b31`); and
`ncode api --check` passed (`r6e74f`). The test run includes the production web
build with wasm-bindgen 0.2.129 on the normal PATH. The development runner was
rebuilt with current dependencies and checked in the browser with Loom selected.
The web setup command updates dependencies and tools together, as described in
`DEV.md`.

Desktop browser checks exercised all six transfer presets, reversed mappings,
all four source fields, 3D rotation, rank windows, keyboard selection and
pinning, the comparison tables, and the PNG preview. The exported PNG decoded
at 1,852 × 1,120 pixels. The in-app browser's automated download did not return
a file; the verified PNG is included with the atlas. The HTML was regenerated
from Rust and checked against both its template and its JSON measurements.
