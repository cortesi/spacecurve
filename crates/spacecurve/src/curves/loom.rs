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
}
