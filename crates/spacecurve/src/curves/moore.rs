//! Closed Moore curves in two or more dimensions.
//!
//! Reflected Hilbert subcurves occupy the `2^dimension` half-size cells in
//! cyclic Gray order. Their endpoints meet across cell faces, including the
//! closing step. See `docs/moore.md` for the construction and continuity proof.

use smallvec::smallvec;

use super::hilbert::Hilbert;
use crate::{
    SpaceCurve, error, ops,
    point::Point,
    spec::GridSpec,
    types::{Coord, Index},
};

/// A closed Hilbert-family traversal with power-of-two side length.
///
/// Each of the `2^dimension` half-size cells contains a reflected Hilbert
/// curve. Consecutive points, including the last and first, share a face for
/// every side length above one. Dimensions must be at least two.
/// Each grid point occurs once; the first point is not repeated at the end.
/// Forward and inverse lookups take `O(dimension * order)` time and
/// `O(dimension)` working memory, without enumerating the top-level cells.
#[derive(Debug)]
pub struct Moore<C: Coord, I: Index> {
    /// Validated hypercubic grid.
    spec: GridSpec<C, I>,
    /// Local Hilbert traversal shared by every half-size cell.
    inner: Hilbert<C, I>,
}

/// Validate the shared registry and constructor constraints.
pub(crate) fn grid_spec<C: Coord, I: Index>(
    dimension: u32,
    size: C,
) -> error::Result<GridSpec<C, I>> {
    if dimension < 2 {
        return Err(error::Error::Shape(
            "Moore requires dimension >= 2".to_string(),
        ));
    }
    GridSpec::power_of_two(dimension, size)
}

impl<C: Coord, I: Index> Moore<C, I> {
    /// Construct a Moore curve with `dimension >= 2` and `size = 2^order`.
    /// A side length of one produces the single-point degenerate curve.
    pub fn from_dimensions(dimension: u32, size: C) -> error::Result<Self> {
        let spec = grid_spec(dimension, size)?;
        Ok(Self {
            spec,
            inner: Hilbert::from_dimensions(dimension, (size >> 1usize).max(C::one()))?,
        })
    }

    /// Number of binary subdivision levels.
    pub fn order(&self) -> u32 {
        self.spec.order().expect("power-of-two grid has an order")
    }

    /// Side length along each axis.
    pub fn size(&self) -> C {
        self.spec.size()
    }

    /// Cell position and local entrance corner, with the last axis in bit 0.
    /// Every local Hilbert curve exits along that axis. The alternating bit
    /// keeps its ends on the faces crossed by the cyclic Gray traversal.
    fn frame(&self, cell: I) -> (I, I) {
        let position = ops::graycode(cell);
        let entrance = ((I::one() << self.dimensions() as usize)
            - I::from(2).expect("two fits index type"))
            ^ position
            ^ (cell & I::one());
        (position, entrance)
    }
}

impl<C: Coord, I: Index> SpaceCurve for Moore<C, I> {
    type Coord = C;
    type Index = I;

    fn name(&self) -> &'static str {
        "Moore"
    }

    fn info(&self) -> &'static str {
        "Closed Hilbert-family curve, built from reflected Hilbert subcurves.\n\
         The last and first grid points are neighbors, so the traversal can loop\n\
         without a long jump. Defined in any dimension >= 2 on power-of-two grids."
    }

    fn dimensions(&self) -> u32 {
        self.spec.dimension()
    }

    fn length(&self) -> I {
        self.spec.length()
    }

    fn point(&self, index: I) -> Point<C> {
        debug_assert!(index < self.length(), "index out of bounds");
        if self.order() == 0 {
            return Point::new(smallvec![C::zero(); self.dimensions() as usize]);
        }

        let half = self.size() >> 1usize;
        let max = half - C::one();
        let (position, entrance) = self.frame(index / self.inner.length());
        let mut point = self.inner.point(index % self.inner.length());
        for (axis, coordinate) in point.0.iter_mut().enumerate() {
            let bit = I::one() << (self.dimensions() as usize - axis - 1);
            if entrance & bit != I::zero() {
                *coordinate = max - *coordinate;
            }
            if position & bit != I::zero() {
                *coordinate = *coordinate + half;
            }
        }
        point
    }

    fn index(&self, point: &Point<C>) -> I {
        debug_assert_eq!(
            point.len(),
            self.dimensions() as usize,
            "point dimension mismatch"
        );
        debug_assert!(
            point.iter().all(|&x| x < self.size()),
            "point out of bounds"
        );
        if self.order() == 0 {
            return I::zero();
        }

        let half = self.size() >> 1usize;
        let max = half - C::one();
        let position = point.iter().fold(I::zero(), |mask, &coordinate| {
            (mask << 1usize)
                | if coordinate >= half {
                    I::one()
                } else {
                    I::zero()
                }
        });
        let cell = ops::igraycode(position);
        let (_, entrance) = self.frame(cell);
        let mut local = point.clone();
        for (axis, coordinate) in local.0.iter_mut().enumerate() {
            *coordinate = *coordinate & max;
            if entrance & (I::one() << (self.dimensions() as usize - axis - 1)) != I::zero() {
                *coordinate = max - *coordinate;
            }
        }
        cell * self.inner.length() + self.inner.index(&local)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn four_by_four_fixture() {
        let curve = Moore::<u32, u64>::from_dimensions(2, 4).unwrap();
        let expected = [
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
        for (index, point) in expected.iter().enumerate() {
            assert_eq!(&*curve.point(index as u64), point);
        }
    }

    #[test]
    fn exhaustive_bijection_and_cycle_adjacency() {
        for (dimension, max_order) in [(2, 7), (3, 4), (4, 3), (5, 2), (6, 2)] {
            for order in 0..=max_order {
                let curve = Moore::<u32, u64>::from_dimensions(dimension, 1 << order).unwrap();
                let mut seen = HashSet::new();
                for index in 0..curve.length() {
                    let p = curve.point(index);
                    assert_eq!(p.dimension(), dimension);
                    assert!(p.iter().all(|&x| x < curve.size()));
                    assert!(seen.insert(p.to_vec()));
                    assert_eq!(curve.index(&p), index);
                    if order > 0 {
                        let next = curve.point((index + 1) % curve.length());
                        let distance: u32 =
                            p.iter().zip(next.iter()).map(|(a, b)| a.abs_diff(*b)).sum();
                        assert_eq!(
                            distance, 1,
                            "dimension {dimension}, order {order}, index {index}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn refinement_preserves_parent_cells() {
        for (dimension, max_order) in [(2, 5), (3, 3), (4, 2), (5, 1), (6, 1)] {
            for order in 0..=max_order {
                let coarse = Moore::<u32, u64>::from_dimensions(dimension, 1 << order).unwrap();
                let fine = Moore::<u32, u64>::from_dimensions(dimension, 2 << order).unwrap();
                for index in 0..fine.length() {
                    let parent: Vec<u32> = fine.point(index).iter().map(|x| x / 2).collect();
                    assert_eq!(&*coarse.point(index >> dimension), parent.as_slice());
                }
            }
        }
    }

    #[test]
    fn validates_shape_and_index_capacity() {
        for dimension in [0, 1] {
            assert!(Moore::<u32, u64>::from_dimensions(dimension, 4).is_err());
        }
        for size in [0, 3, 6] {
            assert!(Moore::<u32, u64>::from_dimensions(2, size).is_err());
        }
        assert!(Moore::<u32, u32>::from_dimensions(2, 1 << 16).is_err());
        assert!(Moore::<u64, u64>::from_dimensions(2, 1 << 32).is_err());
        assert!(Moore::<u128, u128>::from_dimensions(2, 1 << 64).is_err());
        let wide = Moore::<u64, u128>::from_dimensions(2, 1 << 40).unwrap();
        assert_eq!(wide.length(), 1 << 80);
        for index in [0, 1, (1 << 79) + 123, wide.length() - 1] {
            assert_eq!(wide.index(&wide.point(index)), index);
        }
        let narrow = Moore::<u128, u32>::from_dimensions(2, 1 << 15).unwrap();
        for index in [0, 1, (1 << 29) + 123, narrow.length() - 1] {
            assert_eq!(narrow.index(&narrow.point(index)), index);
        }
        let wide = Moore::<u64, u128>::from_dimensions(3, 1 << 40).unwrap();
        assert_eq!(wide.length(), 1 << 120);
        for index in [0, 1, (1 << 119) + 123, wide.length() - 1] {
            assert_eq!(wide.index(&wide.point(index)), index);
        }
        // The cell index must not be narrowed to the coordinate type or u32.
        let many_axes = Moore::<u32, u128>::from_dimensions(127, 2).unwrap();
        for index in [0, 1, (1 << 126) + 123, many_axes.length() - 1] {
            assert_eq!(many_axes.index(&many_axes.point(index)), index);
        }
        assert!(Moore::<u32, u128>::from_dimensions(128, 2).is_err());
        let singleton = Moore::<u32, u32>::from_dimensions(100, 1).unwrap();
        assert_eq!(&*singleton.point(0), &[0; 100]);
        assert_eq!(singleton.index(&singleton.point(0)), 0);
    }
}
