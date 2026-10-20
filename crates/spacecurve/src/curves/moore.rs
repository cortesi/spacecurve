//! The planar Moore curve: four Hilbert quadrants with adjacent endpoints.
//!
//! Joining the last point to the first closes the curve. The construction is
//! described in Voss and Ballon, section II.A, figure 1:
//! <https://arxiv.org/abs/2403.16891>.

use smallvec::smallvec;

use super::hilbert2;
use crate::{
    SpaceCurve, error,
    point::Point,
    spec::GridSpec,
    types::{Coord, Index},
};

/// A closed Hilbert-family traversal of a square with power-of-two side length.
///
/// The four quadrants contain oriented Hilbert curves. Consecutive points,
/// including the last and first, share an edge for every side length above one.
/// Each grid point occurs once; the first point is not repeated at the end.
/// Forward and inverse lookups take `O(order)` time and constant working
/// memory.
#[derive(Debug)]
pub struct Moore<C: Coord, I: Index> {
    /// Validated planar grid.
    spec: GridSpec<C, I>,
}

/// Validate the shared registry and constructor constraints.
pub(crate) fn grid_spec<C: Coord, I: Index>(
    dimension: u32,
    size: C,
) -> error::Result<GridSpec<C, I>> {
    if dimension != 2 {
        return Err(error::Error::Shape(
            "Moore requires dimension 2".to_string(),
        ));
    }
    GridSpec::power_of_two(dimension, size)
}

impl<C: Coord, I: Index> Moore<C, I> {
    /// Construct a planar Moore curve with `size = 2^order`, including one.
    pub fn from_dimensions(dimension: u32, size: C) -> error::Result<Self> {
        Ok(Self {
            spec: grid_spec(dimension, size)?,
        })
    }

    /// Number of binary subdivision levels.
    pub fn order(&self) -> u32 {
        self.spec.order().unwrap()
    }

    /// Side length of the square.
    pub fn size(&self) -> C {
        self.spec.size()
    }
}

impl<C: Coord, I: Index> SpaceCurve for Moore<C, I> {
    type Coord = C;
    type Index = I;

    fn name(&self) -> &'static str {
        "Moore"
    }

    fn info(&self) -> &'static str {
        "Planar closed Hilbert-family curve, built from four Hilbert quadrants.\n\
         The last and first grid points are neighbors, so the traversal can loop\n\
         without a long jump. Defined here in 2D on power-of-two grids."
    }

    fn dimensions(&self) -> u32 {
        2
    }

    fn length(&self) -> I {
        self.spec.length()
    }

    fn point(&self, index: I) -> Point<C> {
        debug_assert!(index < self.length(), "index out of bounds");
        if self.order() == 0 {
            return Point::new_with_dimension(2, smallvec![C::zero(), C::zero()]);
        }

        let half = self.size() >> 1usize;
        let max = half - C::one();
        let quarter = self.length() >> 2usize;
        let quadrant = (index / quarter).to_u32().unwrap();
        let p = hilbert2::hilbert_point::<C, I>(self.order() - 1, index % quarter);
        // Visit lower-left, upper-left, upper-right, lower-right. Both left
        // quadrants enter/exit on their right edge; the right pair do the
        // reverse.
        let (x, y) = match quadrant {
            0 => (max - p[0], p[1]),
            1 => (max - p[0], half + p[1]),
            2 => (half + p[0], self.size() - C::one() - p[1]),
            3 => (half + p[0], max - p[1]),
            _ => unreachable!("validated index has one of four quadrants"),
        };
        Point::new_with_dimension(2, smallvec![x, y])
    }

    fn index(&self, point: &Point<C>) -> I {
        debug_assert_eq!(point.len(), 2, "point dimension mismatch");
        debug_assert!(
            point.iter().all(|&x| x < self.size()),
            "point out of bounds"
        );
        if self.order() == 0 {
            return I::zero();
        }

        let half = self.size() >> 1usize;
        let max = half - C::one();
        let x = point[0];
        let y = point[1];
        let (quadrant, local) = match (x < half, y < half) {
            (true, true) => (0, [max - x, y]),
            (true, false) => (1, [max - x, y - half]),
            (false, false) => (2, [x - half, self.size() - C::one() - y]),
            (false, true) => (3, [x - half, max - y]),
        };
        I::from(quadrant).unwrap() * (self.length() >> 2usize)
            + hilbert2::hilbert_index::<C, I>(self.order() - 1, &local)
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
        for order in 0..=7 {
            let curve = Moore::<u32, u64>::from_dimensions(2, 1 << order).unwrap();
            let mut seen = HashSet::new();
            for index in 0..curve.length() {
                let p = curve.point(index);
                assert!(p.iter().all(|&x| x < curve.size()));
                assert!(seen.insert(p.to_vec()));
                assert_eq!(curve.index(&p), index);
                if order > 0 {
                    let next = curve.point((index + 1) % curve.length());
                    assert_eq!(p[0].abs_diff(next[0]) + p[1].abs_diff(next[1]), 1);
                }
            }
        }
    }

    #[test]
    fn refinement_preserves_parent_cells() {
        for order in 1..=5 {
            let coarse = Moore::<u32, u64>::from_dimensions(2, 1 << order).unwrap();
            let fine = Moore::<u32, u64>::from_dimensions(2, 2 << order).unwrap();
            for index in 0..fine.length() {
                let p = fine.point(index);
                assert_eq!(&*coarse.point(index / 4), &[p[0] / 2, p[1] / 2]);
            }
        }
    }

    #[test]
    fn validates_shape_and_index_capacity() {
        for dimension in [0, 1, 3, 100] {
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
    }
}
