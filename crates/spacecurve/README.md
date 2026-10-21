spacecurve
==========

A Rust library for N-dimensional space-filling curves and spatial indexing.

## Features

*   **Supported Curves:**
    *   **Hilbert** (2D optimized, N-D generic)
    *   **Harmonious Hilbert** (N-D, with consistent ordering on faces containing the origin)
    *   **Moore** (N-D, reflected Hilbert subcurves with adjacent start and end points)
    *   **Peano**, **Coil**, and **Half-coil** (ternary N-D curves with distinct child axis orders)
    *   **Loom** (ternary N-D curve with balanced axis roles and exact regridding)
    *   **Meurthe** (ternary N-D Peano-family curve with direct forward and inverse indexing)
    *   **Z-order / Morton** (optimized bit-interleaving)
    *   **Gray Code** (Binary Reflected)
    *   **H-curve**
    *   **Scan** (Boustrophedon)
    *   **Onion** / **Hairy Onion** (Recursive layer-based)
*   **High Performance:** Uses `SmallVec` to avoid heap allocations for common 2D/3D points, and optimized SWAR algorithms for bit manipulation.
*   **Generic:** Supports N-dimensional mappings where applicable.

## Curve families

| Curve keys | Side lengths | Dimensions | Construction |
| --- | --- | --- | --- |
| `peano` | `3^order` | 1 and above | Keeps the child axis order fixed. |
| `coil` | `3^order` | 1 and above | Reverses axis order in every child. |
| `half-coil` | `3^order` | 1 and above | Reverses axis order in alternating children. |
| `meurthe` | `3^order` | 1 and above | Uses child-dependent axis permutations. |
| `harmonious-hilbert` | `2^order` | 1 and above | Agrees with its lower-dimensional ordering on every coordinate face containing the origin. |
| `moore` | `2^order` | 2 and above | Joins reflected Hilbert subcurves; the final and first cells are neighbors. |

These curves provide direct forward and inverse indexing without storing the
grid. They include the singleton grid (`order = 0`) and reject grids whose
length exceeds the chosen index type. Consecutive cells share a face. Moore
also has this property across its closing edge for every non-singleton grid;
its point sequence lists each cell once without repeating the start.

The ternary families and Harmonious Hilbert follow
[Haverkort's survey, sections 5 and 6](https://arxiv.org/abs/1711.04473).
Harmonious Hilbert's face property concerns a restriction to a face, rather
than an arbitrary projection of the whole curve. Moore extends the four-quadrant
construction to a cycle of `2^dimension` Hilbert subcurves. Its
[construction and proof](../../docs/moore.md) describe the orientation convention
and retain the existing planar ordering.

## Numeric widths

Curves are generic over coordinate and index widths. The default helpers use
`DefaultCoord` (`u32`) and `DefaultIndex` (`u64`). To opt into other widths,
call `curve_from_name_typed::<C, I>` or construct a concrete curve type
directly; there are no runtime width switches.

## Usage

```rust
use std::error::Error;

use spacecurve::{curve_from_name, curve_from_name_typed, SpaceCurve};

fn main() -> Result<(), Box<dyn Error>> {
    // Create a 2D Hilbert curve of order 3 (8x8 grid)
    let curve = curve_from_name("hilbert", 2, 8)?;

    let point = curve.point(10);
    println!("Point at index 10: {:?}", point);

    let index = curve.index(&point);
    assert_eq!(index, 10);

    // Opt into a wider index type for larger grids:
    let wide = curve_from_name_typed::<u32, u128>("scan", 4, 1024)?;
    println!("4D scan length: {}", wide.length());

    Ok(())
}
```

More usage is available in `examples/hilbert.rs`.
