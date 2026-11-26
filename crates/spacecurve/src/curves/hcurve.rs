//! The H-curve of R. Niedermeier, K. Reinhardt and P. Sanders, "Towards Optimal
//! Locality in Mesh-Indexings", in the form for any dimension given by Igor V.
//! Netay, "Cyclic space-filling curves and their clustering property"
//! (arXiv:2006.10286).
//!
//! In `d >= 2` dimensions, the curve of order `n` is a Hamiltonian cycle on the
//! grid of side `2^n`. Each cell shares a face with the next cell, and the last
//! cell shares a face with the first.
//!
//! A cell is a list of `n` digits of `d` bits each, one digit for each
//! coordinate bit. The most significant digit comes first. Bit `b` of a digit
//! is the coordinate bit of axis `d - 1 - b`. A cube of order `k + 1` holds
//! `2^d` subcubes of order `k`, and the curve visits them in Binary Reflected
//! Gray Code order: the subcube of rank `r` has the digit `gray(r)`. Each
//! subcube holds a copy of the cycle of order `k`, with no reflection or
//! rotation, and the curve goes once round that copy. A copy can differ
//! from the cycle only in its first cell (a cyclic shift) and in its direction:
//!
//! - The inner corner of subcube `q` (the corner at the centre of the cube) has
//!   the digits `(!q, ..., !q)`. If the rank of `q` is odd, the curve enters
//!   the subcube at that corner. If the rank is even, the curve enters at the
//!   next cell along axis `d - 1`, `(!q, ..., !q, !q ^ 1)`. The Gray code flips
//!   bit 0 on each even step. Thus consecutive subcubes join corner to corner
//!   across faces normal to axis `d - 1`, and side cell to side cell across all
//!   other faces.
//! - A copy that the curve enters at a corner must end on the side cell of that
//!   corner, and a copy that it enters at a side cell must end on the corner.
//!   Thus each cycle must go along each corner edge in a known direction. A
//!   cycle of order `k >= 2` contains the edge at corner `c` in its subcube
//!   `c`, so it gets the direction from its copy of order `k - 1`. The cycle of
//!   order 1 is the Gray code. Its direction at corner `!q` depends on the
//!   parity of `!q`, but the entry rule depends on the parity of `q`. These
//!   parities are the same only when `d` is even. When `d` is odd, the curve
//!   therefore goes backwards round each copy of order 1 in a cube of order 2.
//!   Each larger cube then gets the correct directions from its subcubes.
//!
//! The entry cell of subcube `q` has the recursive form `E(q) = (!q, E'(q))`,
//! where `E'(q)` is the entry cell one order lower. Thus `entry_position`
//! computes entry positions without lookup tables, and the time for each
//! mapping is quadratic in the order.

use std::marker::PhantomData;

use smallvec::{SmallVec, smallvec};

use crate::{
    error, ops,
    point::Point,
    spacecurve::SpaceCurve,
    spec::GridSpec,
    types::{Coord, Index},
};

/// The H-curve on a hypercube of side `2^order` in `dimension >= 2` dimensions.
///
/// Level `k` is coordinate bit `k`. Its digit selects a subcube of order `k`.
#[derive(Debug)]
pub struct HCurve<C: Coord, I: Index> {
    /// Number of dimensions.
    dimension: u32,
    /// Coordinate bits per axis.
    order: u32,
    /// Number of cells, `2^(order * dimension)`.
    length: I,
    /// Marks the coordinate type.
    _coord: PhantomData<C>,
}

/// Validate the shared registry and constructor constraints.
pub(crate) fn grid_spec<C: Coord, I: Index>(
    dimension: u32,
    size: C,
) -> error::Result<GridSpec<C, I>> {
    if dimension < 2 {
        return Err(error::Error::Shape("dimension must be >= 2".to_string()));
    }
    GridSpec::power_of_two_indexed(dimension, size)
}

impl<C: Coord, I: Index> HCurve<C, I> {
    /// Construct an H-curve that exactly fills a hypercube.
    ///
    /// The dimension must be at least 2. The size must be a power of two, and
    /// the index type must hold `order * dimension` bits with at least one bit
    /// to spare.
    pub fn from_dimensions(dimension: u32, size: C) -> error::Result<Self> {
        let spec = grid_spec::<C, I>(dimension, size)?;
        Ok(Self {
            dimension,
            order: spec.order().expect("power-of-two grid has an order"),
            length: spec.length(),
            _coord: PhantomData,
        })
    }

    /// Bit offset of the digit at `level` in an index.
    fn shift(&self, level: u32) -> usize {
        (self.dimension * level) as usize
    }

    /// Whether the curve goes backwards round copies of order `level`.
    fn reversed(&self, level: u32) -> bool {
        level == 1 && self.dimension % 2 == 1
    }

    /// Position after `steps` cells from position `start`, round a copy of
    /// order `level`.
    fn walk(&self, level: u32, start: I, steps: I) -> I {
        let cells = I::one() << self.shift(level);
        if self.reversed(level) {
            sub_mod(start, steps, cells)
        } else {
            (start + steps) & (cells - I::one())
        }
    }

    /// Number of cells from position `start` to position `end`, round a copy of
    /// order `level`.
    fn steps(&self, level: u32, start: I, end: I) -> I {
        let cells = I::one() << self.shift(level);
        if self.reversed(level) {
            sub_mod(start, end, cells)
        } else {
            sub_mod(end, start, cells)
        }
    }

    /// Position, in the cycle of order `level >= 1`, of the cell where the
    /// curve enters the subcube with digit `digit`.
    fn entry_position(&self, digit: I, level: u32) -> I {
        let opposite = digit ^ ((I::one() << self.dimension as usize) - I::one());
        let rank = ops::igraycode(digit);
        let opposite_rank = ops::igraycode(opposite);
        // In the cycle of order 1, the position of a cell is the rank of its
        // digit. The entry cell is the inner corner when the rank is odd, and
        // the side cell (bit 0 flipped) when the rank is even. Bit 0 of a digit
        // and of its rank flip together.
        let mut entry = opposite_rank ^ is_even(rank);
        let mut opposite_entry = rank ^ is_even(opposite_rank);
        for sub in 1..level {
            // One order up, the entry cell for `digit` is in subcube
            // `opposite`. The copy in that subcube starts at the entry cell for
            // `opposite`. The same applies with `digit` and `opposite`
            // interchanged.
            let shift = self.shift(sub);
            let next_entry = (opposite_rank << shift) | self.steps(sub, opposite_entry, entry);
            opposite_entry = (rank << shift) | self.steps(sub, entry, opposite_entry);
            entry = next_entry;
        }
        entry
    }
}

impl<C: Coord, I: Index> SpaceCurve for HCurve<C, I> {
    type Coord = C;
    type Index = I;

    fn name(&self) -> &'static str {
        "H-curve"
    }

    fn info(&self) -> &'static str {
        "Cyclic Hilbert-like curve (Niedermeier–Reinhardt–Sanders; Netay).\n\
        Visits subcubes in Binary Reflected Gray Code order, each holding a\n\
        cyclically shifted copy of the smaller curve. Continuous on 2^n grids\n\
        in any dimension >= 2, and the last cell is adjacent to the first."
    }

    fn length(&self) -> I {
        self.length
    }

    fn dimensions(&self) -> u32 {
        self.dimension
    }

    fn point(&self, index: I) -> Point<C> {
        debug_assert!(index < self.length, "index out of range");
        let mut coords: SmallVec<[C; 8]> = smallvec![C::zero(); self.dimension as usize];
        // `position` is the position in the cube of order `level + 1`.
        let mut position = index;
        for level in (0..self.order).rev() {
            let shift = self.shift(level);
            let digit = ops::graycode(position >> shift);
            set_digit(&mut coords, level, digit);
            if level > 0 {
                let offset = position & ((I::one() << shift) - I::one());
                position = self.walk(level, self.entry_position(digit, level), offset);
            }
        }
        Point::new_with_dimension(self.dimension, coords)
    }

    fn index(&self, p: &Point<C>) -> I {
        debug_assert_eq!(p.len(), self.dimension as usize, "point dimension mismatch");
        // `position` is the position in the cube of order `level`. A cube of
        // order 0 has one cell.
        let mut position = I::zero();
        for level in 0..self.order {
            let digit = digit_at::<C, I>(p.as_slice(), level);
            let offset = match level {
                0 => I::zero(),
                _ => self.steps(level, self.entry_position(digit, level), position),
            };
            position = (ops::igraycode(digit) << self.shift(level)) | offset;
        }
        position
    }
}

/// `(a - b) mod cells`, for `a, b < cells` and `cells` a power of two.
fn sub_mod<I: Index>(a: I, b: I, cells: I) -> I {
    (a + (cells - b)) & (cells - I::one())
}

/// 1 if `value` is even, else 0.
fn is_even<I: Index>(value: I) -> I {
    (value & I::one()) ^ I::one()
}

/// Digit at `level`: bit `d - 1 - axis` holds bit `level` of coordinate `axis`.
fn digit_at<C: Coord, I: Index>(coords: &[C], level: u32) -> I {
    coords.iter().fold(I::zero(), |digit, &coord| {
        let bit = if (coord >> level as usize) & C::one() == C::one() {
            I::one()
        } else {
            I::zero()
        };
        (digit << 1usize) | bit
    })
}

/// Write `digit` into bit `level` of the coordinates, in the layout of
/// `digit_at`.
fn set_digit<C: Coord, I: Index>(coords: &mut [C], level: u32, digit: I) {
    let dimension = coords.len();
    for (axis, coord) in coords.iter_mut().enumerate() {
        if (digit >> (dimension - 1 - axis)) & I::one() == I::one() {
            *coord = *coord | (C::one() << level as usize);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Number of unit steps between two cells (L1 distance).
    fn distance<C: Coord>(a: &Point<C>, b: &Point<C>) -> u128 {
        a.iter()
            .zip(b.iter())
            .map(|(&x, &y)| {
                let (x, y) = (x.to_u128().unwrap(), y.to_u128().unwrap());
                x.abs_diff(y)
            })
            .sum()
    }

    /// Check every cell of an H-curve: the curve visits each cell once, `index`
    /// inverts `point`, each step moves to a face neighbour, and the last cell
    /// is a face neighbour of the first.
    fn assert_closed_cycle(dimension: u32, size: u32) {
        let curve = HCurve::<u32, u64>::from_dimensions(dimension, size).unwrap();
        let name = format!("hcurve({dimension},{size})");
        let mut seen = vec![false; curve.length() as usize];
        let mut previous = curve.point(curve.length() - 1);
        for index in 0..curve.length() {
            let point = curve.point(index);
            let cell = point
                .iter()
                .fold(0usize, |acc, &c| acc * size as usize + c as usize);
            assert!(!seen[cell], "{name}: {point:?} visited twice, at {index}");
            seen[cell] = true;
            assert_eq!(curve.index(&point), index, "{name}: roundtrip at {index}");
            assert_eq!(
                distance(&previous, &point),
                1,
                "{name}: step to {index} jumps from {previous:?} to {point:?}"
            );
            previous = point;
        }
    }

    /// Run `assert_closed_cycle` for each power-of-two size from 2 to
    /// `max_size`.
    fn assert_closed_cycles_up_to(dimension: u32, max_size: u32) {
        let mut size = 2;
        while size <= max_size {
            assert_closed_cycle(dimension, size);
            size *= 2;
        }
    }

    /// Spot-check a curve too large to enumerate. At indices spread over the
    /// curve, and at both ends, check that `index` inverts `point`, that
    /// coordinates are in range, and that the step to the next index
    /// (cyclically) moves to a face neighbour.
    fn assert_spot_checks<I: Index>(dimension: u32, size: u32) {
        let curve = HCurve::<u32, I>::from_dimensions(dimension, size).unwrap();
        let name = format!("hcurve({dimension},{size}) with {}-bit index", I::BITS);
        let mask = curve.length().to_u128().unwrap() - 1;
        let spread =
            (0..2000u128).map(|i| i.wrapping_mul(0x9e37_79b9_7f4a_7c15_f39c_c060_5ced_c835));
        for sample in [0, mask].into_iter().chain(spread) {
            let index = I::from(sample & mask).unwrap();
            let next = I::from(sample.wrapping_add(1) & mask).unwrap();
            let point = curve.point(index);
            let next_point = curve.point(next);
            assert!(
                point.iter().all(|&c| c < size),
                "{name}: {point:?} out of range"
            );
            assert_eq!(curve.index(&point), index, "{name}: roundtrip at {index:?}");
            assert_eq!(
                distance(&point, &next_point),
                1,
                "{name}: step from {index:?} jumps from {point:?} to {next_point:?}"
            );
        }
    }

    #[test]
    fn closed_cycle_2d() {
        assert_closed_cycles_up_to(2, 128);
    }

    #[test]
    fn closed_cycle_3d() {
        assert_closed_cycles_up_to(3, 32);
    }

    #[test]
    fn closed_cycle_4d() {
        assert_closed_cycles_up_to(4, 8);
    }

    #[test]
    fn closed_cycle_5d_to_8d() {
        assert_closed_cycles_up_to(5, 4);
        assert_closed_cycles_up_to(6, 4);
        assert_closed_cycles_up_to(7, 4);
        assert_closed_cycles_up_to(8, 2);
    }

    #[test]
    fn spot_checks_large_shapes() {
        assert_spot_checks::<u32>(2, 1 << 15);
        assert_spot_checks::<u32>(3, 1 << 10);
        assert_spot_checks::<u32>(31, 2);
        assert_spot_checks::<u64>(3, 1 << 21);
        assert_spot_checks::<u64>(9, 1 << 7);
        assert_spot_checks::<u64>(31, 4);
        assert_spot_checks::<u128>(31, 16);
        assert_spot_checks::<u128>(41, 8);
        assert_spot_checks::<u128>(63, 4);
        assert_spot_checks::<u128>(127, 2);
    }

    #[test]
    fn order_2d_4x4() {
        let curve = HCurve::<u32, u32>::from_dimensions(2, 4).unwrap();
        let expected: [[u32; 2]; 16] = [
            [1, 0],
            [0, 0],
            [0, 1],
            [1, 1],
            [1, 2],
            [0, 2],
            [0, 3],
            [1, 3],
            [2, 3],
            [3, 3],
            [3, 2],
            [2, 2],
            [2, 1],
            [3, 1],
            [3, 0],
            [2, 0],
        ];
        for (index, coords) in expected.iter().enumerate() {
            assert_eq!(curve.point(index as u32).as_slice(), coords, "at {index}");
        }
    }

    #[test]
    fn single_cell_grid() {
        let curve = HCurve::<u32, u32>::from_dimensions(3, 1).unwrap();
        assert_eq!(curve.length(), 1);
        assert_eq!(curve.point(0).as_slice(), &[0, 0, 0]);
        assert_eq!(curve.index(&Point::new(vec![0, 0, 0])), 0);
    }

    #[test]
    fn rejects_invalid_shapes() {
        assert!(HCurve::<u32, u32>::from_dimensions(1, 4).is_err());
        assert!(HCurve::<u32, u32>::from_dimensions(2, 6).is_err());
        assert!(HCurve::<u32, u32>::from_dimensions(2, 1 << 16).is_err());
        assert!(HCurve::<u32, u64>::from_dimensions(32, 4).is_err());
    }
}
