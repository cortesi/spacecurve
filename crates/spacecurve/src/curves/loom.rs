//! Loom: an address-sensitive Peano construction with balanced axis roles.
//!
//! Each root-aligned block of `dimension` subdivision levels uses every
//! physical axis as the fastest axis exactly once, on every recursive branch.
//! The child address chooses among unused axes. This is a finite-phase
//! construction, not a claim of equal physical step counts or optimal locality.

use smallvec::{SmallVec, smallvec};

use crate::{
    SpaceCurve, error,
    error::Error,
    ops,
    point::Point,
    spec::GridSpec,
    types::{Coord, Index},
};

/// A ternary, face-continuous curve with address-sensitive axis scheduling.
///
/// Side lengths are powers of three, including one. The finite grid is a
/// bijection; the nested construction has a continuous, measure-preserving
/// surjection onto the unit cube as its limit. It is not a continuous inverse
/// mapping of the cube to the interval.
#[derive(Debug)]
pub struct Loom<C: Coord, I: Index> {
    /// Validated grid shape and index capacity.
    spec: GridSpec<C, I>,
    /// Ternary digits per coordinate.
    order: u32,
    /// Children per recursive cube; one for a singleton grid.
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
            "Loom size must be a power of three".to_string(),
        ));
    }
    Ok(spec)
}

impl<C: Coord, I: Index> Loom<C, I> {
    /// Construct a curve on a `size^dimension` grid, with `size = 3^order`.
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

/// One physical axis, carried through permutations of the local frame.
#[derive(Clone, Debug)]
struct Axis {
    /// Position in the returned coordinate vector.
    coordinate: usize,
    /// Whether the local coordinate runs in the negative physical direction.
    reversed: bool,
    /// Whether this axis has been fastest in the current dimension-level cycle.
    used: bool,
    /// Raw child trit, used as the secondary scheduling key.
    digit: u8,
}

/// Ordered local frame: the first axis is the fastest.
struct Frame {
    /// Permutation, reflections, and scheduling state in one bounded buffer.
    axes: SmallVec<[Axis; 8]>,
}

impl Frame {
    /// Begin at the low corner with the physical axes in their natural order.
    fn new(dimension: u32) -> Self {
        Self {
            axes: (0..dimension as usize)
                .map(|coordinate| Axis {
                    coordinate,
                    reversed: false,
                    used: false,
                    digit: 0,
                })
                .collect(),
        }
    }

    /// Match child gates, record this node's fastest axis, and schedule its
    /// child.
    fn descend(&mut self) {
        let odd = self
            .axes
            .iter()
            .fold(false, |odd, axis| odd ^ (axis.digit == 1));
        for axis in &mut self.axes {
            axis.reversed ^= odd ^ (axis.digit == 1);
        }
        self.axes[0].used = true;
        if self.axes.iter().all(|axis| axis.used) {
            for axis in &mut self.axes {
                axis.used = false;
            }
        }
        // Stable ties preserve the parent's axis order. Used axes cannot win
        // until the cycle resets; the trit chooses among the unused axes.
        self.axes.sort_by_key(|axis| (axis.used, axis.digit));
    }
}

impl<C: Coord, I: Index> SpaceCurve for Loom<C, I> {
    type Coord = C;
    type Index = I;

    fn name(&self) -> &'static str {
        "Loom"
    }

    fn info(&self) -> &'static str {
        "A ternary curve with address-sensitive, balanced axis roles.\n\
        Every axis is fastest once per dimension-level cycle on every branch.\n\
        Visits each cell exactly once with face-adjacent steps; supports exact\n\
        rank-based regridding between equal-sized data sets in any dimensions.\n\
        Axis-role balance does not imply equal direction counts or optimal locality."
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
    fn every_branch_balances_axis_roles_in_root_aligned_cycles() {
        // Enumerate reachable frame states, rather than a few hand-picked
        // paths.
        for dimension in 2..=4 {
            let mut states = vec![(Frame::new(dimension), vec![0u8; dimension as usize])];
            for level in 0..dimension * 2 {
                let mut next = Vec::new();
                let mut seen = HashSet::new();
                for (frame, counts) in states {
                    for mut rank in 0..3u32.pow(dimension) {
                        let mut child = Frame {
                            axes: frame.axes.clone(),
                        };
                        let mut counts = counts.clone();
                        counts[child.axes[0].coordinate] += 1;
                        assert!(counts.iter().max().unwrap() - counts.iter().min().unwrap() <= 1);
                        if (level + 1) % dimension == 0 {
                            assert!(counts.iter().all(|count| *count == counts[0]));
                        }
                        for axis in &mut child.axes {
                            axis.digit = (rank % 3) as u8;
                            rank /= 3;
                        }
                        child.descend();
                        // Reflections do not affect scheduling. Collapse
                        // equivalent states.
                        let key: Vec<_> = child
                            .axes
                            .iter()
                            .map(|axis| (axis.coordinate, axis.used))
                            .collect();
                        if seen.insert(key) {
                            next.push((child, counts));
                        }
                    }
                }
                states = next;
            }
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
