# Accretion: a center-out curve for sparse 3D views

Accretion is a new experimental construction in this repository. It starts at
the cube center in the continuous limit, prefers outward growth, and retains
exact coverage, face-adjacent finite steps, nested refinement, and direct
forward and inverse indexing. Its design is fixed independently of the data.

Open the [interactive research lab](accretion/index.html). It compares growing
prefixes and thresholded sparse signals with a shared camera, colors, and rank
sequence. The lab can also read a local binary and calculate block entropy.

The result is a useful compromise, not a replacement for Hilbert in every
setting. At 32³, Accretion Balanced reduces the measured outward-prefix error
by **79.1%** relative to this repository's Hilbert implementation. Its large
file intervals occupy larger bounding boxes, and separate bursts make more
unwanted spatial contacts. **Compact is the better starting profile when
sparse-region shape matters more than the strongest radial progression.**

## What is new, and what is established

The proposed contribution is the specific combination of a fixed,
rank-conditioned radial/locality search, its frozen 8³ macro routes, and an
explicit gate rule that lifts those routes to a continuous center-starting
curve at arbitrary binary resolutions. The search does not run when a file
is opened. Different files therefore use the same spatial address system.

![Accretion Balanced and Hilbert at a one-eighth prefix](accretion/preview.png)

The coarse paths differ from all 48 cube symmetries, reversals, and cyclic
shifts of the repository's Hilbert, harmonious Hilbert, Moore, Onion,
H-curve, Z-order, and scan paths on the 8³ grid. This is an executable
non-equivalence check against those implementations, not a proof of novelty
against every published curve.

The literature already contains the main ingredients:

| Prior work | Consequence for this proposal |
| --- | --- |
| [Xu, Nguyen, and Tirthapura: the onion curve](https://arxiv.org/abs/1801.07399) | Shell order is established. Its query-clustering objective concerns spatial queries becoming few file intervals; that is different from making a file interval a compact 3D object. Reversing an order preserves that clustering count. |
| [Haverkort: an inventory of higher-dimensional curves](https://arxiv.org/abs/1711.04473) | Inside-out constructions and many orientation variants predate this work. A center start by itself is not a novelty claim. |
| [Netay: cyclic space-filling curves and clustering](https://arxiv.org/abs/2006.10286) | Cyclic traversal, merging, rank shifts, and center/perimeter behavior are established ideas. |
| [Dafner, Cohen-Or, and Matias: context-based curves](https://theory.stanford.edu/~matias/papers/eg2000.pdf) and [Zhou, Johnson, and Weiskopf: data-driven curves](https://zhou-l.github.io/papers/vis20_sfc_author.pdf) | Optimizing traversals for data coherence is established. Those methods inform this design; Accretion instead fixes a data-independent placement for a 1D sequence. |
| [Haverkort and van Walderveen: locality and bounding-box quality](https://arxiv.org/abs/0806.4787) | Several locality criteria must be measured separately. Good endpoint distances do not establish good whole-interval boxes. |
| [Bos and Haverkort: hyperorthogonal well-folded Hilbert curves](https://doi.org/10.4230/LIPIcs.SOCG.2015.812) | Strong higher-dimensional bounding-box alternatives exist. They were not implemented or measured in this study. |
| [Cortesi: the limits of Hilbert visualisations](https://corte.si/posts/visualisation/hilbert-snake/) | File offsets can substantially change the shape of a region. The experiment samples many starts, rather than choosing one attractive example. |

I did not find this exact construction in the reviewed sources. The search
is a bounded literature review, not a priority claim suitable for publication
without further review. No global optimality is claimed.

## Construction

Let the finite grid side be `S = 8 × 2^m`, and let `h = S/8`. Partition the
cube into 512 equal macro cells. Each profile supplies a frozen Hamiltonian
path through the 8³ macro grid, starting at `(3,3,3)`. Each cell contains a
rotated/reflected ordinary 3D Hilbert curve of side `h`.

The gate rule makes every join exact. A corner is a three-bit mask `e`, with
x in bit zero. Initialize `e = 111`: the first child's entrance is the
corner at the global cube center. Suppose the next macro cell is reached
across axis `k`, through face `s` (`1` for the positive direction).

1. If `e[k] != s`, choose Hilbert exit axis `a = k`.
2. Otherwise choose either of the other axes. The implementation chooses
   `a = (k + 1 + rank % 2) % 3`.
3. The exit corner is `f = e XOR (1 << a)`.
4. The next entrance is `e_next = f XOR (1 << k)`.

Canonical Hilbert enters at `000` and exits along canonical axis 2. Map its
axes to `[(a+1)%3, (a+2)%3, a]`, then reflect the physical axes indicated by
`e`. The exit is on the required face and matches the next child's entrance
in the other two coordinates. The final exit is unconstrained.

The implementation is in
[`curves/accretion`](../crates/spacecurve/src/curves/accretion/mod.rs).
`Accretion::<C,I>::new(side)` selects Balanced;
`with_profile(side, Profile::Radial | Balanced | Compact)` selects a profile.
It supports **3D only**, on power-of-two sides at least eight. The standalone
lab exposes it without substituting an unrelated 2D path in the main atlas.

### Guarantees

**Coverage and inversion.** The macro path visits each macro cell once;
each child Hilbert visits every local voxel once. Permutations and reflections
are bijections. Forward indexing splits rank into macro rank and child rank.
Inverse indexing recovers the macro address, reverses its orientation, and
uses the Hilbert inverse. Both queries take `O(log S)` time. Storage is
constant in `S`: 512 frames and a 512-entry inverse macro map, plus the fixed
route tables and Hilbert state. No full-grid allocation is needed.

**Face adjacency.** Child steps share faces. At a macro join, tangential
coordinates agree and the normal coordinates differ by one voxel. At side
eight each child is a single voxel and the macro Hamiltonian path supplies
adjacency directly. Every finite rank interval is consequently connected.
This does not prevent unrelated intervals from touching.

**Center start.** The first voxel is `(S/2−1, S/2−1, S/2−1)`, one of the eight
nearest-center voxel centers on an even grid. Under the voxel-center embedding
`(p+1/2)/S`, it tends to `(1/2,1/2,1/2)`.

**Refinement.** The same macro route and frames apply at every size, and
Hilbert refinement is nested. For every rank `i` and `j` in `0..8`,
`floor(P_(2S)(8i+j)/2) = P_S(i)`. Reflections preserve this identity. The
continuous curve is the concatenation of 512 scaled Hilbert curves with
matching endpoint gates. It is a continuous surjection and preserves volume
under uniform parameter measure. It is not required to be closed.

**Asymptotic regularity.** Finite concatenation also retains a finite
1/3-Hölder bound in Euclidean distance. Within one child, the space/time scalings cancel in the
Hilbert bound. Across one gate, the triangle inequality gives at most
`2^(2/3)` times the child's Hölder constant. For parameter gaps at least
`1/512`, the cube diameter gives the bound `8√3`. This proves existence of
a finite bound, not a sharp or superior locality constant.

## Why soft layers

For a continuous cube-filling curve, a nondecreasing radius would make the
preimage of each radius an interval. Covering an entire nontrivial shell
requires that interval to contain more than one parameter value. Uncountably
many disjoint intervals of positive length cannot fit into `[0,1]`. Thus the
continuous curve must revisit radii. This argument does not say that every
finite-grid shell traversal must jump.

Even before continuity, a thin cubic shell has order `r²` voxels but an
order `r³` bounding box. Making a file interval wrap an entire shell therefore
inflates its box by order `r`. Soft radial bands allow compact pieces instead.

We examined a more recursive construction consisting of a central half-size
cube followed by 56 quarter-size blocks. Its chosen whole-block corner gates
encountered parity conflicts. Split blocks or different gates might repair
that approach; this study does not claim such constructions are impossible.
The fixed macro route has a simpler proof and a directly testable tradeoff.

## Search and reproducibility

The search starts with the repository's 8³ Moore cycle, shifted to `(3,3,3)`
and cut into an open path. It mixes endpoint backbite and internal 2-opt
segment reversals. Both keep the first voxel fixed and preserve coverage and
face adjacency. An annealing schedule explores paths and retains the best
training objective encountered.

For macro rank `i`, let `t_i=(i+1/2)/512`, and define
`q(p) = (max_a |2p_a+1−8| / 8)^3`. This is continuous enclosed-cube volume
at a macro voxel center, not an exact discrete radial CDF. The loss is

```
mean_i (t_i − q(p_i))²
  + λ × mean_{k in {8,32}} mean_i (||p_(i+k) − p_i||₂² / k^(2/3)).
```

The second term measures endpoints at two lags. Whole-interval box quality is
an independent evaluation criterion. A sum of radii alone would be invariant
under permutation and could not guide this search.

The final experiment used four weights (`0`, `0.002`, `0.01`, `0.03`), three
seeds (`17`, `29`, `43`), and one million proposed moves per trial: **12 million
proposals**. A [preliminary 200,000-proposal sweep](accretion/search-pilot.csv)
informed the longer search.
The full 12 final trials, including unselected paths, are retained in
[search.json](accretion/search.json) and [search.csv](accretion/search.csv).

| Profile | λ | Seed | Training radial RMSE | Training lag cost |
| --- | ---: | ---: | ---: | ---: |
| Radial | 0.002 | 43 | 0.178718 | 3.208973 |
| Balanced | 0.01 | 43 | 0.195469 | 2.452336 |
| Compact | 0.03 | 17 | 0.246292 | 1.755142 |

Each profile is the minimum training loss among the three seeds at its
weight. The weight-zero searches are retained; they did not find the lowest
observed radial error. This is evidence of search limitations, not a
contradiction. Frozen tables are normative. Search floating-point `exp` and
`powf` can differ across platforms; path hashes identify the exact artifacts.
The integer RNG reduces modulo in `u64` before narrowing, including on 32-bit
hosts.

## Experiment design

All orders are measured on 16³, 32³, and 64³ grids. The lab embeds full 16³
and 32³ geometry and measurements at all three sizes. Baselines are the
actual repository implementations, not independent reimplementations:

- Native Hilbert; center-shifted Moore, after checking its cycle closure.
- Reversed Onion, retaining and counting its jumps.
- The repository's H-curve, center-shifted after checking its cycle closure,
  as for Moore. The H-curve rows were regenerated after the repository
  H-curve was made continuous and closed in odd dimensions. Earlier runs
  measured its native order, which had internal jumps; all other rows are
  unchanged.
- A simple radius-sorted Hilbert order: sort voxels by L∞ radius, using
  Hilbert rank to break ties. It deliberately allows jumps.

Coverage, duplicate count, consecutive steps, radial prefixes, spatial
neighbor rank gaps, sparse contacts, and components are exhaustive. For
interval shape, 256 starts are sampled with replacement for each length and
split. Lengths are the sorted unique set
`{16,64,256,1024,4096,N/8,N/4}`, restricted to the grid volume `N`. Cached
64-point boxes accelerate queries without approximating extrema.

The same starts are used for every curve. There are two fixed SplitMix64
seeds, called `train` and `eval` in the exports. Neither interval sample nor
any sparse fixture was used to select the frozen routes; the macro objective
alone selected them. The reported `eval` values are a distinct offset sample,
not evidence of population significance or a generalization guarantee.

**Outward prefix excess** averages, over every nonempty prefix, its mean
normalized L∞ radius minus the minimum attainable mean at that cardinality.
Zero is the radius-sorted ideal. This order-sensitive metric is distinct
from the radial loss used in search.

**Interval box inflation** is inclusive axis-aligned voxel-box volume divided
by interval length. **Interval diameter** is exact L∞ diameter divided by the
cube root of interval length. We export mean, nearest-rank p95, and sampled
maximum. **Inverse locality** is rank separation, divided by grid volume,
across every undirected spatial face edge. These are different objectives.

Sparse fixtures include one burst, four separated bursts, repeated short
bursts, and a per-rank fixed hash control with roughly 1/32 occupancy. The
three binned fixtures use the same 64 normalized rank bins at every size.
The fixed threshold is 5.5 bits/byte. Each maximal contiguous hot rank run
defines a feature. False contacts are face edges between distinct features;
component excess measures fragmentation within features.
The live view's component count instead measures the union of visible voxels;
different features can merge there. The exported feature-component count
keeps their identities separate.

Six fixed orthographic projections measure collision and feature-mixing
proxies. They count coincident projected lattice addresses, without voxel
footprints, transparency, shading, or perspective. They are not perceptual
visibility measurements. This distinction follows the separation between
discovery, access, and spatial relationships in
[Elmqvist and Tsigas's occlusion taxonomy](https://www.umiacs.umd.edu/~elm/projects/occmgt/occmgt.pdf).

## Results

At 32³, all three Accretion profiles, Hilbert, and shifted Moore cover every
voxel exactly once with zero non-face steps. Reversed Onion has 149 non-face
steps; radius-sorted Hilbert has 4,363. The table uses `eval` windows of 4,096
voxels (one eighth of the cube) and the four-burst fixture:

| Order | Outward excess ↓ | Box inflation mean / p95 ↓ | False contacts ↓ | Projection mixing ↓ |
| --- | ---: | ---: | ---: | ---: |
| Accretion Radial | 0.04149 | 5.745 / 8.000 | 448 | 32.06% |
| Accretion Balanced | 0.04211 | 4.393 / 6.125 | 320 | 30.17% |
| Accretion Compact | 0.06032 | 2.927 / 4.594 | 80 | 23.89% |
| Hilbert | 0.20118 | 1.566 / 2.000 | 64 | 17.30% |
| Moore, center shifted | 0.17724 | 1.587 / 2.000 | 127 | 15.96% |
| Onion, reversed | 0.00000 | 4.688 / 7.750 | 0 | 73.58% |
| Radial-sort Hilbert | 0.00000 | 4.932 / 8.000 | 0 | 65.45% |

Center-shifting Moore is insufficient to produce strong global outward
growth. Balanced improves outward excess by 79.1% over Hilbert and 76.2%
over shifted Moore. Compact improves it by 70.0% over Hilbert, while reducing
the Balanced profile's four-burst false contacts from 320 to 80. Hilbert
remains better on that contact measure and on large interval boxes.

There is no single sparse-visibility winner. The four-burst overlap proxy
is 84.98% for Balanced, 85.66% for Compact, and 86.17% for Hilbert: a modest
advantage for Accretion on that proxy. But feature mixing is worse, as the
table shows. Strict shell controls reduce overlap further while strongly
mixing different features in projection. Zero false contacts at one fixture
is not general separation: reversed Onion has 1,608 contacts on the striped
fixture at the same grid size.

![The same four sparse bursts under Accretion Compact and Hilbert](accretion/sparse-preview.png)

Small intervals inside Hilbert children retain Hilbert-like compactness.
At 64³, mean box inflation for 256-voxel windows is 1.758 for Balanced and
1.791 for Hilbert. This small sampled difference is not evidence that
Accretion improves Hilbert's local bound. The penalty appears when windows
span many macro cells. At the same 64³ grid, one-eighth-volume windows have
mean inflation 4.356 for Balanced, 2.905 for Compact, and 1.591 for Hilbert.
Inverse spatial-neighbor locality is also worse:
at 32³ the mean normalized rank gap is 0.03056 for Balanced, 0.02639 for
Compact, and 0.01161 for Hilbert.

For genuinely independent Bernoulli hot/cold voxels, a bijection only permutes
an identically distributed sample. **No fixed curve can improve expected
occupancy or any occupancy-only visibility statistic in that model.** The
single hash realization is a negative control, not a significance test.
Potential benefits must depend on file structure, feature identity, offset
interpretability, or interaction.

The [complete JSON](accretion/metrics.json) and [CSV](accretion/metrics.csv)
retain all grids, intervals, fixtures, and measured maxima, including results
that favor the controls. The interactive radial chart and paired sparse
views expose the same tradeoffs without requiring one particular camera.

## Practical entropy use

The lab reads local files in chunks, with no upload or network dependency.
Shannon entropy is calculated for non-overlapping byte blocks. A short final
block uses its actual length; a one-byte block has zero entropy. Auto size is
`max(256, ceil(file_bytes / voxel_count))`, so a fine grid does not force
very short, downward-biased entropy estimates. For a small file, select a larger manual
block size if entropy estimation rather than fine offset resolution matters.

When blocks outnumber voxels, a voxel takes the **maximum of consecutive
block entropies**, preserving short high-entropy peaks. This is explicitly
not the entropy of pooled bytes. When blocks are fewer, blocks repeat over
consecutive ranks. Thresholded-out ranks are transparent; optional context
points are a separate visual aid and do not enter live measurements.

Changing resolution can change automatic block size and thus the signal.
For controlled comparisons, hold grid, block size, threshold, prefix, and
camera constant. Entropy alone does not identify encryption, compression,
malware, or meaningful content. The fixed fixtures test layout behavior;
they are not an empirical corpus of real binary files.

## Validation and performance

Core tests exhaust all profiles at sides 8, 16, and 32 for bounds, uniqueness,
inversion, and face adjacency. Refinement is checked pointwise at 8→16 and
16→32. Additional tests exercise a side `2^40` with `u128` indices, a wider
coordinate type than index type, invalid capacities, and the cube-symmetry
non-equivalence checks. Study generation exhaustively checks all paths
through 64³. Search-delta tests compare every segment reversal on a 4³ path
against a full objective recomputation. Metric tests cover independent toy
geometry, radial invariance, exact fixtures, and cached versus brute-force
interval bounds.

The workspace suite passed 241 tests, including the production WebAssembly
build; its existing full-resolution AllRGB image test remains ignored.
`smoketest/accretion-math.mjs` checks the actual viewer math, including every
source bin surviving resampling, peak aggregation, known entropy values, and
JavaScript radial results against Rust's exports. The final search source
reproduced all twelve recorded paths and CSV rows exactly on this machine.

Browser acceptance covered prefix playback, linked camera controls, threshold
changes, both grids, the 64³ measurement selector, empty prefixes, and local
file input. A known 1,048,713-byte file produced 4,097 blocks at 256 bytes,
correctly retaining its 137-byte final block and 8,197 visible ranks on 32³.
At a manual 64-byte block size and 16³, all 16,387 blocks were max-aggregated
into the view, producing the independently checked 1,028 visible ranks.
An empty file preserved the current signal. The browser reported no console
errors during these checks.

Acceptance receipts: workspace tests `rf2d4a`, final focused lab tests
`r24aed`, tidy check `rb0789`, and API freshness `rcb1cf` (documentation-only
drift). The final viewer changes were also checked by the Node math suite,
regenerated through the CLI, and exercised in the browser.

The [timing probe](accretion/timings.csv) records three warmed release-mode
samples of 100,000 forward and inverse queries per family and size. Median
Balanced point/index times on this machine were 30.2/41.3 ns at side 32,
68.9/126.6 ns at side 1024, and 149.0/299.2 ns at side `2^20`. Hilbert took
41.2/77.7, 81.7/166.2, and 157.8/333.1 ns respectively. Fixed macro lookup
replaces three binary recursion levels; it does not require a grid cache.
These are local timing observations without CPU pinning or frequency
control, not portable performance guarantees.

Reproduce from the repository root:

```sh
mkdir -p tmp/accretion
cargo run -p spacecurve --release --example accretion_search -- tmp/accretion/research 1000000 > tmp/accretion/search.csv
cargo test -p spacecurve --example accretion_search
cargo run -p spacecurve --release --example accretion_bench > tmp/accretion/timings.csv
cargo run -p scurve -- accretion-lab docs/accretion/index.html
node smoketest/accretion-math.mjs
ncode test -p spacecurve curves::accretion
ncode test -p scurve accretion
```

[environment.json](accretion/environment.json) records the environment and
baseline revision. The search JSON includes all coordinate arrays and their
SHA-256 hashes; table comments identify the selected paths. To regenerate a
table, encode each selected macro coordinate as `x + 8*y + 64*z` in rank order.

## What remains open

The strongest next experiment is a real binary corpus with labeled offset
regions, fixed entropy windows, offset translations, and multiple thresholds.
It should compare discovery and region discrimination across several views,
including slice, cutaway, and depth-peeling interactions. A controlled user
study would test whether the radial offset cue helps more than the larger
region boxes hurt.

Other useful extensions are interval-box objectives during search, joint
optimization of child gates, a larger or genuinely multiscale macro route,
and a well-folded Hilbert baseline. Data-dependent placement may improve
feature separation, but would sacrifice the stable offset-to-position map
and require storage or reproduction of the chosen order. None of those
benefits is established by the present results.
