//! The Onion Curve is a space-filling curve named after the core concept of
//! "peeling" an N-dimensional hypercube layer by layer, like an onion.
//!
//! See: <https://arxiv.org/abs/1801.07399>
//!
//! Notes:
//! * L=2 uses a continuous Gray‑code generalisation (O(N-1) then reversed
//!   O(N-1) with the last coordinate as the discriminator).
//! * For N>2 and L>2 this implementation can have non-face-adjacent steps. It
//!   uses an onion on each half-face instead of a boustrophedon stripe.
//!
//! The full implementation (core logic plus 2D/L2/rectangular/3D
//! specialisations) lives in this single module to make the traversal easier to
//! follow.
//!
//! A finite-grid ordering and a continuous space-filling limit have different
//! constraints. In particular, parity obstructions on some odd grids do not
//! prove that every finite three-dimensional shell traversal must jump.

use crate::{
    error, ops,
    point::Point,
    spacecurve::SpaceCurve,
    spec::GridSpec,
    types::{Coord, Index},
};

/// Onion curve operating on L∞ shells in N‑D.
#[derive(Debug)]
pub struct OnionCurve<C: Coord, I: Index> {
    /// Number of dimensions in the grid.
    dimensions: u32,
    /// Side length per dimension.
    side_length: C,
    /// Total number of points (L^N).
    length: I,
}

impl<C: Coord, I: Index> OnionCurve<C, I> {
    /// Construct a new Onion curve for `dimensions` and `side_length`.
    pub fn new(dimensions: u32, side_length: C) -> error::Result<Self> {
        let spec = GridSpec::<C, I>::new(dimensions, side_length)?;
        Ok(Self {
            dimensions: spec.dimension(),
            side_length: spec.size(),
            length: spec.length(),
        })
    }
}

impl<C: Coord, I: Index> SpaceCurve for OnionCurve<C, I> {
    type Coord = C;
    type Index = I;
    fn name(&self) -> &'static str {
        "Onion"
    }

    fn info(&self) -> &'static str {
        "Peels L∞ layers. L=2 uses a face-continuous Gray-code generalisation; higher-dimensional shells can contain jumps in this implementation."
    }

    fn dimensions(&self) -> u32 {
        self.dimensions
    }

    fn length(&self) -> I {
        self.length
    }

    fn index(&self, p: &Point<C>) -> I {
        debug_assert_eq!(
            p.len(),
            self.dimensions as usize,
            "point dimension mismatch"
        );
        debug_assert!(
            p.iter().all(|&c| c < self.side_length),
            "point coordinate out of bounds"
        );
        onion_index_nd(self.dimensions, self.side_length, p)
    }

    fn point(&self, index: I) -> Point<C> {
        debug_assert!(index < self.length, "index out of bounds");
        let coords = onion_point_nd(self.dimensions, self.side_length, index % self.length);
        Point::new_with_dimension(self.dimensions, coords)
    }
}

/// Describes a single L∞ shell within the onion traversal.
#[derive(Clone, Copy, Debug)]
struct Shell<C: Coord, I: Index> {
    /// Layer index from the outside (0 is the outermost shell).
    level: C,
    /// Side length of the cube for this shell (after trimming `level` layers).
    side: C,
    /// Cumulative number of points before this shell begins.
    offset: I,
}

/// Checked exponent helper backed by the validated grid specification.
fn pow_size<C: Coord, I: Index>(base: C, exp: u32) -> I {
    let base_index = I::from(base).expect("size fits index type");
    ops::checked_pow(base_index, exp).expect("grid specification prevents overflow")
}

/// Locate the shell that contains `index`.
fn shell_for_index<C: Coord, I: Index>(dimension: u32, side: C, index: I) -> Shell<C, I> {
    let mut shell = Shell {
        level: C::zero(),
        side,
        offset: I::zero(),
    };
    loop {
        let inner = shell.side.saturating_sub(two());
        let size = pow_size::<C, I>(shell.side, dimension) - pow_size::<C, I>(inner, dimension);
        if index < shell.offset + size {
            return shell;
        }
        shell = Shell {
            level: shell.level + C::one(),
            side: inner,
            offset: shell.offset + size,
        };
    }
}

/// Locate the shell that contains `point`.
fn shell_for_point<C: Coord, I: Index>(dimension: u32, side: C, point: &[C]) -> Shell<C, I> {
    let level = point
        .iter()
        .map(|&c| c.min(side - C::one() - c))
        .min()
        .unwrap_or_else(C::zero);
    let shell_side = side - level - level;
    Shell {
        level,
        side: shell_side,
        // The outer shells hold every point outside the cube of this shell.
        offset: pow_size::<C, I>(side, dimension) - pow_size::<C, I>(shell_side, dimension),
    }
}

/// Full onion index for a point in an N-D cube.
///
/// A 1D shell holds only its two endpoints, so the 1D curve is the identity
/// order. The 2D curve is a continuous spiral. Higher dimensions peel L∞
/// shells: in a 3D cube of side > 2 each shell follows the published 3D order.
/// Otherwise a shell of side 2 follows the Gray-code order, and every other
/// shell follows the rectangular onion with equal sides.
fn onion_index_nd<C: Coord, I: Index>(dimension: u32, side: C, point: &[C]) -> I {
    if dimension == 0 || side.is_zero() {
        return I::zero();
    }
    match dimension {
        1 => to_index::<C, I>(point[0]),
        2 => onion_index_2d::<C, I>(side, point),
        _ => {
            let shell = shell_for_point::<C, I>(dimension, side, point);
            let local: Vec<C> = point.iter().map(|&c| c - shell.level).collect();
            let within = if dimension == 3 && side > two() {
                onion_shell_index_3d::<C, I>(shell.side, &local)
            } else if shell.side == two() {
                onion_index_l2::<C, I>(dimension, &local)
            } else {
                onion_index_rect::<C, I>(&vec![shell.side; dimension as usize], &local)
            };
            shell.offset + within
        }
    }
}

/// Inverse of `onion_index_nd`.
fn onion_point_nd<C: Coord, I: Index>(dimension: u32, side: C, index: I) -> Vec<C> {
    if dimension == 0 || side.is_zero() {
        return vec![];
    }
    match dimension {
        1 => vec![to_coord::<C, I>(index)],
        2 => onion_point_2d::<C, I>(side, index),
        _ => {
            let shell = shell_for_index::<C, I>(dimension, side, index);
            let within = index - shell.offset;
            let local = if dimension == 3 && side > two() {
                onion_shell_point_3d::<C, I>(shell.side, within)
            } else if shell.side == two() {
                onion_point_l2::<C, I>(dimension, within)
            } else {
                onion_point_rect::<C, I>(&vec![shell.side; dimension as usize], within)
            };
            local.into_iter().map(|c| c + shell.level).collect()
        }
    }
}

// === Specialisations ===

/// Compute the onion index for L=2 using Gray-code generalisation.
fn onion_index_l2<C: Coord, I: Index>(n: u32, p: &[C]) -> I {
    if n == 0 {
        return I::zero();
    }
    let dim_prev = n - 1;
    let volume_prev = I::one()
        .checked_shl(dim_prev)
        .expect("volume fits index type"); // 2^(N-1)
    let last = p[n as usize - 1];
    let i_prev = onion_index_l2::<C, I>(dim_prev, &p[..n as usize - 1]);
    if last.is_zero() {
        i_prev
    } else {
        (volume_prev - I::one()) - i_prev + volume_prev
    }
}

/// Inverse for the `L=2` specialised onion index.
fn onion_point_l2<C: Coord, I: Index>(n: u32, index: I) -> Vec<C> {
    if n == 0 {
        return vec![];
    }
    let dim_prev = n - 1;
    let volume_prev = I::one()
        .checked_shl(dim_prev)
        .expect("volume fits index type");
    let (last, i_prev) = if index < volume_prev {
        (C::zero(), index)
    } else {
        let idx = index - volume_prev;
        (C::one(), (volume_prev - I::one()) - idx)
    };
    let mut p = onion_point_l2::<C, I>(dim_prev, i_prev);
    p.push(last);
    p
}

/// Compute the onion index for 2D (continuous spiral).
pub(crate) fn onion_index_2d<C: Coord, I: Index>(l: C, p: &[C]) -> I {
    if l <= C::one() {
        return I::zero();
    }
    let x = p[0];
    let y = p[1];
    let l_i = to_index::<C, I>(l);
    let x_i = to_index::<C, I>(x);
    let y_i = to_index::<C, I>(y);
    let one_i = I::one();
    let two_i = one_i + one_i;
    let three_i = two_i + one_i;
    let four_i = two_i + two_i;
    // 1) Bottom edge
    if y.is_zero() {
        return x_i;
    }
    // 2) Right edge
    if x == l - C::one() {
        return (l_i - one_i) + y_i;
    }
    // 3) Top edge
    if y == l - C::one() {
        return three_i * l_i - three_i - x_i;
    }
    // 4) Left edge
    if x.is_zero() {
        return four_i * l_i - four_i - y_i;
    }
    // 5) Inner
    let outer = four_i * l_i - four_i;
    let p_inner = vec![x - C::one(), y - C::one()];
    outer + onion_index_2d::<C, I>(l.saturating_sub(two()), &p_inner)
}

/// Inverse of `onion_index_2d`.
pub(crate) fn onion_point_2d<C: Coord, I: Index>(l: C, index: I) -> Vec<C> {
    if l == C::one() {
        return vec![C::zero(), C::zero()];
    }
    if l.is_zero() {
        unreachable!("L==0 is rejected by OnionCurve::new");
    }

    let l_i = to_index::<C, I>(l);
    let one_i = I::one();
    let two_i = one_i + one_i;
    let three_i = two_i + one_i;
    let four_i = two_i + two_i;
    let outer_layer_size = four_i * l_i - four_i;

    if index >= outer_layer_size {
        // Inner square
        let p_inner = onion_point_2d::<C, I>(l.saturating_sub(two()), index - outer_layer_size);
        return vec![p_inner[0] + C::one(), p_inner[1] + C::one()];
    }

    // Outer layer
    if index < l_i {
        return vec![to_coord::<C, I>(index), C::zero()];
    }
    if index < two_i * l_i - one_i {
        return vec![l - C::one(), to_coord::<C, I>(index - l_i + one_i)];
    }
    if index < three_i * l_i - two_i {
        return vec![
            to_coord::<C, I>(three_i * l_i - three_i - index),
            l - C::one(),
        ];
    }
    vec![C::zero(), to_coord::<C, I>(four_i * l_i - four_i - index)]
}

/// Compute the index of a point in the rectangular onion order of a box.
///
/// The order visits the outer layer of the box, then the inner box. The outer
/// layer is ordered by partition `P_j`, the points whose first boundary axis is
/// `j`, then by the low and high half-faces of axis `j`. Each half-face is a
/// rectangular onion with one dimension fewer.
fn onion_index_rect<C: Coord, I: Index>(sizes: &[C], p: &[C]) -> I {
    match sizes.len() {
        0 => return I::zero(),
        1 => return to_index::<C, I>(p[0]),
        _ => {}
    }
    let boundary = sizes
        .iter()
        .zip(p)
        .position(|(&l, &q)| q.is_zero() || q + C::one() == l);
    let Some(j) = boundary else {
        let inner: Vec<C> = sizes.iter().map(|&l| l - two()).collect();
        let inner_point: Vec<C> = p.iter().map(|&q| q - C::one()).collect();
        let outer: I = volume::<C, I>(sizes.iter().copied()) - volume(inner.iter().copied());
        return outer + onion_index_rect::<C, I>(&inner, &inner_point);
    };
    let offset = (0..j).fold(I::zero(), |acc, k| acc + partition_size::<C, I>(sizes, k));
    let face: Vec<C> = face_sizes(sizes, j).collect();
    // A boundary coordinate other than zero lies on the high half-face.
    let side_offset = if p[j].is_zero() {
        I::zero()
    } else {
        volume(face.iter().copied())
    };
    let face_point: Vec<C> = p[..j]
        .iter()
        .map(|&q| q - C::one())
        .chain(p[j + 1..].iter().copied())
        .collect();
    offset + side_offset + onion_index_rect::<C, I>(&face, &face_point)
}

/// Side lengths of one half-face of outer partition `P_j`. Axes before `j`
/// lose both ends, which earlier partitions hold, and axes after `j` keep their
/// full length.
fn face_sizes<C: Coord>(sizes: &[C], j: usize) -> impl Iterator<Item = C> {
    sizes[..j]
        .iter()
        .map(|&l| l.saturating_sub(two()))
        .chain(sizes[j + 1..].iter().copied())
}

/// Number of cells in a rectangle with side lengths `sizes`.
fn volume<C: Coord, I: Index>(sizes: impl IntoIterator<Item = C>) -> I {
    sizes.into_iter().fold(I::one(), |acc, x| {
        acc.checked_mul(&to_index::<C, I>(x))
            .expect("rectangle volume fits the validated curve length")
    })
}

/// Cells in outer partition `P_j`: a half-face on each side of axis `j`, or a
/// single half-face when `L_j == 1`.
fn partition_size<C: Coord, I: Index>(sizes: &[C], j: usize) -> I {
    let half_face: I = volume(face_sizes(sizes, j));
    if sizes[j] >= two() {
        half_face
            .checked_add(&half_face)
            .expect("partition fits the validated curve length")
    } else {
        half_face
    }
}

/// Inverse of `onion_index_rect`.
fn onion_point_rect<C: Coord, I: Index>(sizes: &[C], index: I) -> Vec<C> {
    match sizes.len() {
        0 => return vec![],
        1 => return vec![to_coord::<C, I>(index)],
        _ => {}
    }
    let inner: Vec<C> = sizes.iter().map(|&l| l.saturating_sub(two())).collect();
    let outer: I = volume::<C, I>(sizes.iter().copied()) - volume(inner.iter().copied());
    if index >= outer {
        let inner_point = onion_point_rect::<C, I>(&inner, index - outer);
        return inner_point.into_iter().map(|q| q + C::one()).collect();
    }

    let mut index = index;
    let mut boundary = None;
    for j in 0..sizes.len() {
        let size = partition_size::<C, I>(sizes, j);
        if index < size {
            boundary = Some(j);
            break;
        }
        index = index - size;
    }
    let j = boundary.expect("index lies on the outer layer");

    let face: Vec<C> = face_sizes(sizes, j).collect();
    let half_face: I = volume(face.iter().copied());
    let (boundary_coord, index) = if index < half_face {
        (C::zero(), index)
    } else {
        (sizes[j] - C::one(), index - half_face)
    };
    let mut face_point = onion_point_rect::<C, I>(&face, index).into_iter();
    let mut p: Vec<C> = face_point.by_ref().take(j).map(|q| q + C::one()).collect();
    p.push(boundary_coord);
    p.extend(face_point);
    p
}

/// Index of a shell-local point within one shell of a 3D cube, in an order that
/// mirrors the published 3D definition.
///
/// The order visits the x = 0 face, then the x = last face, each as a 2D
/// spiral. Then it visits the band between them: the y = 0 side of the band,
/// then its y = last side, each as its z = 0 edge, its z-interior spiral and
/// its z = last edge. Last come the z = 0 and z = last spirals that lie between
/// those two sides.
fn onion_shell_index_3d<C: Coord, I: Index>(side: C, local: &[C]) -> I {
    let [x, y, z] = [local[0], local[1], local[2]];
    let last = side - C::one();
    let face_area = pow_size::<C, I>(side, 2);
    if x.is_zero() {
        return onion_index_2d::<C, I>(side, &[y, z]);
    }
    if x == last {
        return face_area + onion_index_2d::<C, I>(side, &[y, z]);
    }

    // The point lies in the band, so side >= 3.
    let inner = side - two();
    let edge = to_index::<C, I>(inner);
    let inner_area = pow_size::<C, I>(inner, 2);
    let band_side = edge + inner_area + edge;
    let band_x = x - C::one();
    let mut offset = face_area + face_area;
    if y.is_zero() || y == last {
        if y == last {
            offset = offset + band_side;
        }
        return if z.is_zero() {
            offset + to_index::<C, I>(band_x)
        } else if z == last {
            offset + edge + inner_area + to_index::<C, I>(band_x)
        } else {
            offset + edge + onion_index_2d::<C, I>(inner, &[band_x, z - C::one()])
        };
    }
    offset = offset + band_side + band_side;
    if z == last {
        offset = offset + inner_area;
    }
    offset + onion_index_2d::<C, I>(inner, &[band_x, y - C::one()])
}

/// Inverse of `onion_shell_index_3d`.
fn onion_shell_point_3d<C: Coord, I: Index>(side: C, index: I) -> Vec<C> {
    let last = side - C::one();
    let face_area = pow_size::<C, I>(side, 2);
    if index < face_area + face_area {
        let (x, index) = if index < face_area {
            (C::zero(), index)
        } else {
            (last, index - face_area)
        };
        let yz = onion_point_2d::<C, I>(side, index);
        return vec![x, yz[0], yz[1]];
    }

    let index = index - face_area - face_area;
    let inner = side - two();
    let edge = to_index::<C, I>(inner);
    let inner_area = pow_size::<C, I>(inner, 2);
    let band_side = edge + inner_area + edge;
    if index < band_side + band_side {
        let (y, index) = if index < band_side {
            (C::zero(), index)
        } else {
            (last, index - band_side)
        };
        if index < edge {
            return vec![C::one() + to_coord::<C, I>(index), y, C::zero()];
        }
        let index = index - edge;
        if index < inner_area {
            let xz = onion_point_2d::<C, I>(inner, index);
            return vec![xz[0] + C::one(), y, xz[1] + C::one()];
        }
        return vec![C::one() + to_coord::<C, I>(index - inner_area), y, last];
    }

    let index = index - band_side - band_side;
    let (z, index) = if index < inner_area {
        (C::zero(), index)
    } else {
        (last, index - inner_area)
    };
    let xy = onion_point_2d::<C, I>(inner, index);
    vec![xy[0] + C::one(), xy[1] + C::one(), z]
}

/// Return the constant `2` in the coordinate type.
fn two<T: Coord>() -> T {
    T::one() + T::one()
}

/// Convert a coordinate value into an index type for arithmetic.
pub(crate) fn to_index<C: Coord, I: Index>(value: C) -> I {
    I::from(value).expect("value fits index type")
}

/// Convert an index back into a coordinate value.
pub(crate) fn to_coord<C: Coord, I: Index>(value: I) -> C {
    C::from(value).expect("value fits coordinate type")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructor_guards() {
        // L==0 rejected
        assert!(OnionCurve::<u32, u32>::new(2, 0).is_err());
        // N==0 rejected
        assert!(OnionCurve::<u32, u32>::new(0, 4).is_err());
        // Valid small shapes
        let c = OnionCurve::<u32, u32>::new(2, 3).unwrap();
        assert_eq!(c.length(), 9);
    }

    #[test]
    fn one_dimension_is_identity() {
        for size in 1..=9 {
            let curve = OnionCurve::<u32, u32>::new(1, size).unwrap();
            for idx in 0..curve.length() {
                let p = curve.point(idx);
                assert_eq!(&p[..], &[idx], "point({idx}) for size {size}");
                assert_eq!(curve.index(&p), idx, "index([{idx}]) for size {size}");
            }
        }
    }

    #[test]
    fn roundtrip_dims_2_to_4_sizes_upto_8() {
        for dim in 2..=4 {
            for size in 2..=8 {
                let curve = OnionCurve::<u32, u32>::new(dim, size).unwrap();
                for idx in 0..curve.length() {
                    let p = curve.point(idx);
                    assert_eq!(
                        curve.index(&p),
                        idx,
                        "roundtrip failed for dim {dim}, size {size}, idx {idx}"
                    );
                }
            }
        }
    }
}
