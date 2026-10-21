# Moore curves in N dimensions

Spacecurve's Moore curve now supports every dimension `d >= 2` on grids with
side length `2^m`. Its 2D ordering is unchanged. In 3D, eight reflected Hilbert
subcurves form a closed traversal of the cube. The atlas therefore includes
Moore in its 2D, 3D, and AllRGB modes.

Closed higher-dimensional Moore variants are established constructions.
[Robert Dickau illustrates 3D examples](https://www.robertdickau.com/hilbert3d.html)
and explains that different arrangements of the smaller curves are possible.
The planar construction appears in
[Voss and Ballon, section II.A](https://arxiv.org/abs/2403.16891).
The rule below specifies this implementation's extension to arbitrary dimensions;
it does not claim a unique canonical orientation.

## Construction

Let `h = 2^(m-1)` and `L = h^d`. Each of the `2^d` half-size cells contains one
order `m-1` Hilbert traversal. Our Hilbert implementation starts at the zero
corner and ends at `(0, ..., 0, h-1)`.

For an index `i`, split it into cell index `j = floor(i/L)` and local index
`k = i mod L`. Define these `d`-bit masks, with the last coordinate in bit zero:

```text
g = j XOR (j >> 1)              # cell position, in cyclic Gray order
K = 2^d - 2                    # all bits set except the last coordinate
e = K XOR g XOR (j AND 1)       # local entrance corner
```

Compute the Hilbert point `p = H(k)` within the half-size cell. For each axis,
reflect `p` to `h-1-p` if its bit in `e` is set. Then add `h` if its bit in `g`
is set. At side length one, return the single zero point directly.

The inverse extracts `g` from the high coordinate bits and decodes `j` with
inverse Gray code. Undo the translation and reflections, then apply the
Hilbert inverse to recover `k`. The result is `j*L + k`.

Both lookups require `O(d*m)` time and `O(d)` working memory. They do not
enumerate the `2^d` cells or allocate the full curve.

## Why it is a closed space-filling curve

**Coverage and inverse.** Gray code visits every half-size cell exactly once.
Each reflected Hilbert traversal visits every point of its cell exactly once.
The cells are disjoint, and each transformation is invertible. Thus the whole
finite traversal is a bijection.

**Neighboring cells.** Within a Hilbert subcurve, consecutive grid cells share
a face. Its entrance corner is `e_j` and its exit corner is `f_j = e_j XOR 1`.
Consecutive Gray cells differ in one bit. Since the parity of `j` alternates,

```text
e_(j+1) XOR f_j = g_(j+1) XOR g_j
```

The endpoints therefore differ only along the axis of the crossed cell face.
They also lie on that face: for a higher bit this follows from `K`; bit zero
changes only when `j` is even. The final Gray cell returns to the first across
the highest bit, so the same argument covers the closing step.

**Closure.** The first point is `(h-1, ..., h-1, 0)`. The last is
`(h, h-1, ..., h-1, 0)`. Their Manhattan distance is one. The finite point list
does not repeat its start; its implicit final edge closes the cycle.

**Continuous limit.** The outer cells and their reflections stay fixed as
resolution increases. Each child then follows nested Hilbert refinement.
After normalization, the child endpoints coincide at their shared gates and
the first and last points converge to the same face center. The resulting
limit is a continuous closed surjection onto the unit hypercube. This is one
Moore subdivision followed by Hilbert recursion, rather than Moore recursion
inside every child.

Dimension one is excluded: a line of more than two distinct grid points has
no face-adjacent Hamiltonian cycle. The singleton grid remains supported for
every `d >= 2`. Non-singleton grids must fit their total point count in the
chosen index type.

## Checks

Tests preserve the existing 4 × 4 planar fixture and exhaustively check
bijection, face adjacency including closure, and nested refinement in two
through six dimensions. Sparse checks exercise wide indices, including a
127-dimensional side-two grid with `u128` indices. The GUI and CLI AllRGB
tests pair Moore's 2D and 3D traversals at the same rank.
