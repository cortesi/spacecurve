# Shape preservation: Loom, Hilbert, and Meurthe

[Open the interactive comparison](loom/shape-comparison.html).

The comparison carries identical binary shapes through each curve family. It
shows the source beside all three results, with linked cell inspection and
separate measures of fragmentation, lost neighbors, and new contacts. Rotate
the 3D views or inspect slices to distinguish overlap in the drawing from
contact in the grid.

```sh
cargo run --release -p scurve -- shape-comparison docs/loom/shape-comparison.html
```

The command writes an offline HTML file and a complete
[JSON companion](loom/shape-comparison.data.json). Both contain the exact
permutations, source component labels, and measurements. All curve ranks,
shape masks, and reported measurements come from Rust. The browser renders
those results and colors the selected mask's fragments.

## Controlled grids

Hilbert uses powers of two. Loom and Meurthe use powers of three. No
nontrivial grid is native to all three, so comparing their native grids alone
would change the number and position of the input samples.

Each experiment instead fixes a common source grid and an equal-cardinality
target grid. Every family receives exactly the same foreground cells. The
following three sizes are tested in both directions:

| Common volume | Common image | Samples | Native without sampling |
| --- | --- | ---: | --- |
| 9³ | 27² | 729 | Loom and Meurthe |
| 16³ | 64² | 4,096 | Hilbert |
| 25³ | 125² | 15,625 | Neither family radix |

For each grid and curve, choose the smallest supported native side `N` at
least as large as the common side `S`. Embed each common coordinate `i` in
that grid, obtain its native curve rank, and sort the sampled cells by rank.
Pair equal positions in the source and target sorted lists. This defines an
exact permutation. It does not interpolate, duplicate, or omit cells.

Two coordinate policies are available:

- **Voxel centers:** `floor((2*i + 1)*N / (2*S))`. This selects the native voxel
  nearest the common voxel center, with exact ties toward the larger index.
- **Endpoint coordinates:** `floor((i*(N-1) + floor((S-1)/2)) / (S-1))`. This
  uniformly samples between the first and last native coordinates.

Both policies are injective when `N >= S`, and both reproduce the native
order when `N == S`. Skipping native cells can introduce jumps in the sampled
order. Each panel reports its native grid sizes and sampled-order jump rates.
These experiments compare **curve plus sampling policy**. Results from the
two policies remain separate.

## Shapes and placements

The suite contains a solid ball or disk, an unequal-sided box, a hollow shell
or ring, a diagonal slab, a diagonal capsule, a dumbbell with a thin bridge,
and two disjoint balls. Their definitions use normalized voxel centers
`(i + 0.5)/S - 0.5`. They do not depend on curve ranks or the sampling policy.

Seven predetermined transforms include the centered shape, three translations,
an axis rotation, and two oblique rotations. The exact parameters appear in
the interface and JSON. The suite is fixed before comparing the results.

Some rotations produce identical masks, especially for spheres. Such cases
remain selectable but carry a `duplicate_of` reference. Summaries use unique
masks within each shape. Per-shape summaries weight those unique variants
equally. An overall summary weights the seven shape means equally. Grid sizes,
directions, and sampling policies are never pooled.

Face connectivity uses four neighbors in 2D and six in 3D. A thin bridge can
already break during source rasterization. The source component count is
shown, and each source component receives its own label. A disconnected
source mask is not evidence of a curve breaking an originally connected
raster region.

## Reading the measurements

| Measurement | Definition | Interpretation |
| --- | --- | --- |
| Pieces | Target face components, counted separately for each source label | Shows fragmentation without hiding it through merges |
| Extra fragments | Pieces minus source components | Zero means no original component split |
| Largest pieces | Sum of the largest target piece of each source component, divided by foreground mass | One means every original component remains whole; separate components can still touch |
| Islands | Binary target foreground components, allowing different source labels to touch | Splitting and merging can cancel in this number |
| Retained edges | Fraction of occupied source face-neighbor edges that remain target face-neighbor edges | Measures loss of original local connections |
| New neighbors | Fraction of occupied target face-neighbor edges whose source cells were not face neighbors | Measures added local connections; does not alone establish a false region merge |
| Merged pairs | Distinct source component label pairs that touch in the target | Exposes false contact between originally separate regions |
| Merge contacts | Target face-neighbor edges joining different source labels | Counts the extent of those contacts |
| 95% edge distance | R7 95th percentile of transported source-edge Euclidean lengths | Measured in target cell widths, comparable within one setup |
| Boundary per cell | Exposed foreground faces, including domain boundaries, divided by foreground cells | Describes compactness; a smaller value can result from unwanted contacts |
| Bounding-box fill | Foreground cells divided by the cells in their bounding box | Describes compactness, without certifying shape preservation |

All edges and cells are enumerated. An absent denominator is reported as
unavailable rather than zero. Every mapped cell has an exact inverse.
The tests include identity transport and hand-built examples that isolate
splits, merges, missing edges, and unavailable metrics.

The example selectors identify advantages and disadvantages for a named
metric. A Loom win over both competitors requires a strictly better result
than both; a tie or a smaller loss does not count as a win. The full preset
suite remains visible, including cases that favor the other curves.

## Limits and baselines

These are controlled synthetic mask experiments, not a universal curve
ranking. The choice of shape, placement, resolution, curve orientation, and
sampling policy can change the outcome. The comparisons measure connectivity
and local geometry. They do not certify preservation of holes, tunnels,
topology, or semantic features in scientific data.

Dimensionality also limits edge preservation. A full `16³` foreground has
11,520 source edges; a full `64²` target has 8,064. Even an ideal permutation
could retain at most 70% of those source edges. The corresponding ceilings
for `9³ → 27²` and `25³ → 125²` are 72.22% and 68.89%. Mask-specific limits
differ. New neighbors are therefore a descriptive measure, while contacts
between separate original component labels identify actual region mergers.

Loom uses the [project construction](loom.md). Hilbert uses the repository's
specialized 2D implementation and generic N-D implementation. These results
do not cover every Hilbert variant. Meurthe uses the standard library curve,
following section 6 of [Haverkort's survey](https://arxiv.org/abs/1711.04473).
Exhaustive tests compare its coordinates and inverse ranks with the atlas's
independent recursive reference. Other tests check coverage, face adjacency,
and distinction from Loom. Haverkort's
[interdimensional study](https://arxiv.org/abs/1211.0175) describes stronger
orientation and cross-dimensional properties of specific existing families;
Loom does not inherit those properties from sharing a rank-transfer method.

The generator and measurements are in
`crates/scurve/src/atlas/shapes.rs`. The editable display template is
`crates/scurve/assets/shape-comparison.html`.

## Two instructive results

These examples use the same `16³ → 64²` grids and voxel-center sampling.
Hilbert is native on these grids; Loom and Meurthe are sampled. The percentages
below are the foreground mass retained in the largest target piece of each
original component, summed across components.

| Preset | Loom | Hilbert | Meurthe |
| --- | ---: | ---: | ---: |
| Ball, Offset B | 55.6% | 30.5% | 32.3% |
| Separate blobs, Offset C | 22.0% | 61.0% | 43.9% |

In the shifted ball, Loom retains a larger connected core. It also produces
more pieces than Hilbert (34 versus 26), and retains fewer original neighbor
edges (24.6% versus 43.9%). A large core and faithful local neighborhoods are
different qualities.

![Shifted ball: Loom retains a larger core](loom/shape-win.png)

For the two separate blobs, Hilbert retains larger pieces and keeps the source
regions separate. Loom and Meurthe each introduce one face contact between
the original regions. Loom produces 25 pieces, Hilbert 11, and Meurthe 18.

![Separate blobs: Loom fragments more and introduces a false contact](loom/shape-loss.png)

Across the full unique-mask suite at this resolution and policy, the
equal-weight mean of shape means for largest pieces is 34.7% for Loom,
28.9% for Hilbert, and 35.4% for Meurthe. This favors Loom over this Hilbert
baseline on retained core mass, but not over Meurthe. Change the metric,
placement, direction, resolution, or sampling policy in the lab to inspect
where that conclusion changes.

The figures are PNG exports from the interactive page. Choose the named
preset and use **Export PNG** to regenerate them. The advantage figure colors
target pieces separately; the disadvantage figure keeps original-region
colors so false contacts remain visible.
