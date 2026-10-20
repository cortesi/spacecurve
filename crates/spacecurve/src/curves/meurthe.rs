//! Meurthe's ternary Peano-family curve in any dimension.
//!
//! The child permutation follows section 6 of Haverkort's survey,
//! <https://arxiv.org/abs/1711.04473>. In the parent's fastest-first frame,
//! raw child trits equal to two retain their order at the front. The remaining
//! axes follow in reverse order. Reflections match the child's entry and exit
//! gates to the ternary reflected Gray-code traversal.

use std::mem;

use smallvec::{SmallVec, smallvec};

use crate::{
    SpaceCurve, error,
    error::Error,
    ops,
    point::Point,
    spec::GridSpec,
    types::{Coord, Index},
};

/// A face-continuous Meurthe curve on a grid with power-of-three side lengths.
///
/// Forward and inverse lookups take `O(dimension * order)` time and
/// `O(dimension)` working memory. They do not enumerate or store the grid.
#[derive(Debug)]
pub struct Meurthe<C: Coord, I: Index> {
    /// Validated shape and index capacity.
    spec: GridSpec<C, I>,
    /// Number of ternary subdivision levels.
    order: u32,
    /// Number of children per cube; one for a singleton grid.
    radix: I,
}

/// Validate the shared registry and constructor constraints.
pub(crate) fn grid_spec<C: Coord, I: Index>(
    dimension: u32,
    size: C,
) -> error::Result<GridSpec<C, I>> {
    let spec = GridSpec::new(dimension, size)?;
    let three = C::from(3).expect("three fits coordinate type");
    let mut remaining = size;
    while remaining > C::one() && (remaining % three).is_zero() {
        remaining = remaining / three;
    }
    if remaining != C::one() {
        return Err(Error::Size(
            "Meurthe size must be a power of three".to_string(),
        ));
    }
    Ok(spec)
}

impl<C: Coord, I: Index> Meurthe<C, I> {
    /// Construct a `size^dimension` curve, with `size = 3^order`, including
    /// one.
    pub fn from_dimensions(dimension: u32, size: C) -> error::Result<Self> {
        let spec = grid_spec(dimension, size)?;
        let three = C::from(3).expect("three fits coordinate type");
        let mut remaining = size;
        let mut order = 0;
        while remaining > C::one() {
            remaining = remaining / three;
            order += 1;
        }
        let radix = if order == 0 {
            I::one()
        } else {
            ops::checked_pow(I::from(3).expect("three fits index type"), dimension)
                .expect("child count fits validated curve length")
        };
        Ok(Self { spec, order, radix })
    }

    /// Number of ternary subdivision levels.
    pub fn order(&self) -> u32 {
        self.order
    }

    /// Side length per axis.
    pub fn size(&self) -> C {
        self.spec.size()
    }
}

/// One physical axis in the current local frame.
#[derive(Clone, Copy)]
struct Axis {
    /// Position in the returned coordinate vector.
    coordinate: usize,
    /// Whether the local axis runs in the negative physical direction.
    reversed: bool,
    /// Raw child-rank trit, before Gray-code reflection.
    digit: u8,
}

/// Fastest-first axes and a reusable buffer for their next permutation.
struct Frame {
    /// Current frame, with reflections attached to physical axes.
    axes: SmallVec<[Axis; 8]>,
    /// Scratch space avoids allocating at each recursive level.
    next: SmallVec<[Axis; 8]>,
}

impl Frame {
    /// Start at the low corner in natural axis order.
    fn new(dimension: u32) -> Self {
        Self {
            axes: (0..dimension as usize)
                .map(|coordinate| Axis {
                    coordinate,
                    reversed: false,
                    digit: 0,
                })
                .collect(),
            next: SmallVec::with_capacity(dimension as usize),
        }
    }

    /// Match the gates, then apply Meurthe's child-dependent axis permutation.
    fn descend(&mut self) {
        let odd = self
            .axes
            .iter()
            .fold(false, |odd, axis| odd ^ (axis.digit == 1));
        for axis in &mut self.axes {
            axis.reversed ^= odd ^ (axis.digit == 1);
        }
        self.next.clear();
        self.next
            .extend(self.axes.iter().filter(|axis| axis.digit == 2).copied());
        self.next.extend(
            self.axes
                .iter()
                .rev()
                .filter(|axis| axis.digit != 2)
                .copied(),
        );
        mem::swap(&mut self.axes, &mut self.next);
    }
}

impl<C: Coord, I: Index> SpaceCurve for Meurthe<C, I> {
    type Coord = C;
    type Index = I;

    fn name(&self) -> &'static str {
        "Meurthe"
    }

    fn info(&self) -> &'static str {
        "A ternary Peano-family curve with child-dependent axis permutations.\n\
        Visits every grid cell once with face-adjacent steps in any dimension.\n\
        Side lengths are powers of three, with direct point and index lookup.\n\
        Follows the Meurthe construction in Haverkort's survey, section 6."
    }

    fn dimensions(&self) -> u32 {
        self.spec.dimension()
    }

    fn length(&self) -> I {
        self.spec.length()
    }

    fn point(&self, mut index: I) -> Point<C> {
        debug_assert!(index < self.length(), "index out of bounds");
        let three = C::from(3).expect("three fits coordinate type");
        let index_three = I::from(3).expect("three fits index type");
        let mut coordinates = smallvec![C::zero(); self.dimensions() as usize];
        let mut frame = Frame::new(self.dimensions());
        let mut span = self.length();
        let mut side = self.size();
        for _ in 0..self.order {
            span = span / self.radix;
            side = side / three;
            let mut rank = index / span;
            index = index % span;
            for axis in &mut frame.axes {
                axis.digit = (rank % index_three).to_u8().expect("trit fits u8");
                rank = rank / index_three;
            }
            let mut odd = false;
            for axis in frame.axes.iter().rev() {
                let digit = if odd ^ axis.reversed {
                    2 - axis.digit
                } else {
                    axis.digit
                };
                coordinates[axis.coordinate] = coordinates[axis.coordinate]
                    + C::from(digit).expect("trit fits coordinate type") * side;
                odd ^= axis.digit == 1;
            }
            frame.descend();
        }
        Point::new(coordinates)
    }

    fn index(&self, point: &Point<C>) -> I {
        debug_assert_eq!(
            point.len(),
            self.dimensions() as usize,
            "point dimension mismatch"
        );
        debug_assert!(
            point.iter().all(|&c| c < self.size()),
            "point coordinate out of bounds"
        );
        let three = C::from(3).expect("three fits coordinate type");
        let index_three = I::from(3).expect("three fits index type");
        let mut frame = Frame::new(self.dimensions());
        let mut index = I::zero();
        let mut side = self.size();
        for _ in 0..self.order {
            side = side / three;
            let mut odd = false;
            let mut rank = I::zero();
            for axis in frame.axes.iter_mut().rev() {
                let digit = (point[axis.coordinate] / side % three)
                    .to_u8()
                    .expect("trit fits u8");
                axis.digit = if odd ^ axis.reversed {
                    2 - digit
                } else {
                    digit
                };
                odd ^= axis.digit == 1;
                rank = rank * index_three + I::from(axis.digit).expect("trit fits index type");
            }
            index = index * self.radix + rank;
            frame.descend();
        }
        index
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn exhaustive_bijection_and_face_adjacency() {
        for (dimension, order) in [(1, 4), (2, 4), (3, 3), (4, 2), (5, 2), (6, 1), (9, 1)] {
            let side = 3u32.pow(order);
            let curve = Meurthe::<u32, u64>::from_dimensions(dimension, side).unwrap();
            assert_eq!(curve.order(), order);
            let mut seen = HashSet::new();
            let mut previous = curve.point(0);
            for index in 0..curve.length() {
                let point = curve.point(index);
                assert!(point.iter().all(|&value| value < side));
                assert!(
                    seen.insert(point.to_vec()),
                    "duplicate in {dimension}D at {index}"
                );
                assert_eq!(curve.index(&point), index, "{dimension}D at {index}");
                if index > 0 {
                    let distance: u32 = point
                        .iter()
                        .zip(previous.iter())
                        .map(|(a, b)| a.abs_diff(*b))
                        .sum();
                    assert_eq!(distance, 1, "{dimension}D at {index}");
                }
                previous = point;
            }
            assert_eq!(curve.point(0).as_slice(), vec![0; dimension as usize]);
            assert_eq!(previous.as_slice(), vec![side - 1; dimension as usize]);
        }
    }

    #[test]
    fn refinement_preserves_parent_cells_and_rank_blocks() {
        for (dimension, side) in [(1, 9), (2, 9), (3, 9), (4, 3), (5, 3)] {
            let coarse = Meurthe::<u32, u64>::from_dimensions(dimension, side).unwrap();
            let fine = Meurthe::<u32, u64>::from_dimensions(dimension, side * 3).unwrap();
            let children = 3u64.pow(dimension);
            for index in 0..fine.length() {
                let parent = Point::new(
                    fine.point(index)
                        .iter()
                        .map(|value| value / 3)
                        .collect::<Vec<_>>(),
                );
                assert_eq!(parent, coarse.point(index / children));
            }
        }
    }

    #[test]
    fn guards_singletons_and_wide_indices() {
        for (dimension, side) in [(0, 3), (2, 0), (2, 2), (2, 6), (2, 10), (41, 3)] {
            assert!(Meurthe::<u32, u64>::from_dimensions(dimension, side).is_err());
        }
        assert!(Meurthe::<u64, u32>::from_dimensions(1, 3u64.pow(21)).is_err());
        assert!(Meurthe::<u32, u32>::from_dimensions(21, 3).is_err());
        let narrow = Meurthe::<u32, u32>::from_dimensions(4, 3u32.pow(5)).unwrap();
        for index in [0, 1, narrow.length() / 2, narrow.length() - 1] {
            assert_eq!(narrow.index(&narrow.point(index)), index);
        }
        let singleton = Meurthe::<u32, u32>::from_dimensions(100, 1).unwrap();
        assert_eq!(singleton.order(), 0);
        assert_eq!(singleton.length(), 1);
        assert_eq!(singleton.point(0).as_slice(), vec![0; 100]);
        assert_eq!(singleton.index(&singleton.point(0)), 0);
        let wide = Meurthe::<u64, u128>::from_dimensions(3, 3u64.pow(20)).unwrap();
        assert!(wide.length() > u64::MAX as u128);
        for index in [
            0,
            1,
            wide.length() / 2,
            wide.length() - 2,
            wide.length() - 1,
        ] {
            assert_eq!(wide.index(&wide.point(index)), index);
        }
        let very_wide = Meurthe::<u128, u128>::from_dimensions(1, 3u128.pow(80)).unwrap();
        assert_eq!(
            very_wide.point(very_wide.length() - 1)[0],
            very_wide.length() - 1
        );
    }
}
