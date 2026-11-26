//! Loom: an address-sensitive Peano construction with balanced axis roles.
//!
//! Each root-aligned block of `dimension` subdivision levels uses every
//! physical axis as the fastest axis exactly once, on every recursive branch.
//! The child address chooses among unused axes. This is a finite-phase
//! construction, not a claim of equal physical step counts or optimal locality.

use super::ternary::{Rule, ternary_curve};
use crate::{
    SpaceCurve,
    error::{self, Error},
    point::Point,
    types::{Coord, Index},
};

ternary_curve!(
    /// A ternary, face-continuous curve with address-sensitive axis scheduling.
    ///
    /// Side lengths are powers of three, including one. The finite grid is a
    /// bijection; the nested construction has a continuous, measure-preserving
    /// surjection onto the unit cube as its limit. It is not a continuous
    /// inverse mapping of the cube to the interval.
    Loom,
    Rule::Loom
);

impl<C: Coord, I: Index> Loom<C, I> {
    /// Map a grid cell to an equal-cardinality Loom grid through its rank.
    ///
    /// This is an exact, reversible rearrangement, with no interpolation or
    /// collisions. For dimensions `d` and `e` and orders `k` and `l`, it
    /// requires `d * k == e * l`. Spatial neighborhoods can still be torn.
    /// Both the point shape and coordinate bounds are checked here.
    pub fn regrid(&self, point: &Point<C>, target: &Self) -> error::Result<Point<C>> {
        if self.length() != target.length() {
            return Err(Error::Size(
                "regridding requires equal numbers of cells".to_string(),
            ));
        }
        if point.len() != self.dimensions() as usize {
            return Err(Error::Shape("point dimension mismatch".to_string()));
        }
        if point.iter().any(|&coordinate| coordinate >= self.size()) {
            return Err(Error::Size("point coordinate out of bounds".to_string()));
        }
        Ok(target.point(self.index(point)))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn exhaustive_bijection_and_face_adjacency() {
        for (dimension, order) in [(1, 4), (2, 4), (3, 3), (4, 2), (5, 2), (6, 1), (8, 1)] {
            let curve = Loom::<u32, u64>::from_dimensions(dimension, 3u32.pow(order)).unwrap();
            let mut seen = HashSet::new();
            let mut previous = curve.point(0);
            for index in 0..curve.length() {
                let point = curve.point(index);
                assert!(point.iter().all(|&value| value < curve.size()));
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
            assert_eq!(
                previous.as_slice(),
                vec![curve.size() - 1; dimension as usize]
            );
        }
    }

    #[test]
    fn refinement_preserves_every_parent_cell_and_rank_block() {
        for (dimension, size) in [(1, 9), (2, 9), (3, 9), (4, 3), (5, 3)] {
            let coarse = Loom::<u32, u64>::from_dimensions(dimension, size).unwrap();
            let fine = Loom::<u32, u64>::from_dimensions(dimension, size * 3).unwrap();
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
    fn independently_derived_gate_and_schedule_fixtures() {
        let square = Loom::<u32, u64>::from_dimensions(2, 27).unwrap();
        for (rank, point) in [
            (0, [0, 0]),
            (1, [0, 1]),
            (26, [2, 8]),
            (27, [3, 8]),
            (28, [3, 7]),
            (80, [8, 8]),
            (81, [9, 8]),
            (242, [26, 8]),
            (243, [26, 9]),
            (364, [13, 13]),
            (485, [0, 17]),
            (486, [0, 18]),
            (647, [17, 18]),
            (648, [18, 18]),
            (728, [26, 26]),
        ] {
            assert_eq!(square.point(rank).as_slice(), &point);
            assert_eq!(square.index(&Point::new(point.to_vec())), rank);
        }
        let cube = Loom::<u32, u64>::from_dimensions(3, 9).unwrap();
        for (rank, point) in [
            (0, [0, 0, 0]),
            (1, [0, 1, 0]),
            (26, [2, 2, 2]),
            (27, [3, 2, 2]),
            (80, [8, 2, 2]),
            (81, [8, 3, 2]),
            (82, [8, 3, 1]),
            (242, [8, 8, 2]),
            (243, [8, 8, 3]),
            (364, [4, 4, 4]),
            (485, [0, 0, 5]),
            (486, [0, 0, 6]),
            (647, [0, 5, 6]),
            (648, [0, 6, 6]),
            (728, [8, 8, 8]),
        ] {
            assert_eq!(cube.point(rank).as_slice(), &point);
            assert_eq!(cube.index(&Point::new(point.to_vec())), rank);
        }
    }

    #[test]
    fn exact_regridding_roundtrips_and_preserves_all_cells() {
        let square = Loom::<u32, u64>::from_dimensions(2, 27).unwrap();
        for (dimension, side) in [(3, 9), (6, 3)] {
            let source = Loom::<u32, u64>::from_dimensions(dimension, side).unwrap();
            let mut seen = HashSet::new();
            for index in 0..source.length() {
                let point = source.point(index);
                let mapped = source.regrid(&point, &square).unwrap();
                assert_eq!(square.regrid(&mapped, &source).unwrap(), point);
                assert!(seen.insert(mapped.to_vec()));
            }
        }
        let wrong_size = Loom::<u32, u64>::from_dimensions(2, 9).unwrap();
        assert!(square.regrid(&square.point(0), &wrong_size).is_err());
        assert!(square.regrid(&Point::new(vec![0]), &square).is_err());
        assert!(square.regrid(&Point::new(vec![27, 0]), &square).is_err());
    }

    #[test]
    fn guards_singletons_and_wide_indices() {
        for (dimension, side) in [(0, 3), (2, 0), (2, 2), (2, 6), (2, 10), (41, 3)] {
            assert!(Loom::<u32, u64>::from_dimensions(dimension, side).is_err());
        }
        let singleton = Loom::<u32, u32>::from_dimensions(100, 1).unwrap();
        assert_eq!(singleton.point(0).as_slice(), vec![0; 100]);
        assert_eq!(singleton.index(&singleton.point(0)), 0);
        let wide = Loom::<u64, u128>::from_dimensions(3, 3u64.pow(20)).unwrap();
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
        let very_wide = Loom::<u128, u128>::from_dimensions(1, 3u128.pow(80)).unwrap();
        assert_eq!(
            very_wide.point(very_wide.length() - 1)[0],
            very_wide.length() - 1
        );
    }
}
