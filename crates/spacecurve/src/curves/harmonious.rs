//! Haverkort's Harmonious Hilbert curve in any dimension.
//!
//! The binary Gray-code children use the signed permutations and traversal
//! reversals from section 5 of <https://arxiv.org/abs/1711.04473>. Coordinate
//! zero is axis 1 in that paper. Restricting the traversal to any coordinate
//! face containing the origin gives the corresponding lower-dimensional
//! traversal; see also section 5 of <https://arxiv.org/abs/1211.0175>.

use std::mem;

use smallvec::{SmallVec, smallvec};

use crate::{
    SpaceCurve, error,
    point::Point,
    spec::GridSpec,
    types::{Coord, Index},
};

/// A face-continuous Harmonious Hilbert curve on a power-of-two grid.
///
/// Forward and inverse lookups take `O(dimension * order)` time and
/// `O(dimension)` working memory without enumerating the grid. On faces
/// containing the origin, the cell order agrees with the same curve in the
/// remaining dimensions.
#[derive(Debug)]
pub struct HarmoniousHilbert<C: Coord, I: Index> {
    /// Validated grid shape and index capacity.
    spec: GridSpec<C, I>,
    /// Binary subdivision levels per coordinate.
    order: u32,
    /// Mask for one child rank; zero for a singleton grid.
    child_mask: I,
}

/// Validate the shared registry and constructor constraints.
pub(crate) fn grid_spec<C: Coord, I: Index>(
    dimension: u32,
    size: C,
) -> error::Result<GridSpec<C, I>> {
    let spec = GridSpec::<C, I>::power_of_two(dimension, size)?;
    spec.require_index_bits_lt(I::BITS)?;
    Ok(spec)
}

impl<C: Coord, I: Index> HarmoniousHilbert<C, I> {
    /// Construct a `size^dimension` curve, with `size = 2^order`, including
    /// one.
    pub fn from_dimensions(dimension: u32, size: C) -> error::Result<Self> {
        let spec = grid_spec(dimension, size)?;
        let order = spec.order().expect("power-of-two grid has an order");
        let child_mask = if order == 0 {
            I::zero()
        } else {
            // A non-singleton grid has dimension * order < I::BITS.
            (I::one() << dimension as usize) - I::one()
        };
        Ok(Self {
            spec,
            order,
            child_mask,
        })
    }

    /// Number of binary subdivision levels.
    pub fn order(&self) -> u32 {
        self.order
    }

    /// Side length per axis.
    pub fn size(&self) -> C {
        self.spec.size()
    }
}

/// One local axis mapped into the physical coordinate frame.
#[derive(Clone, Copy)]
struct Axis {
    /// Position in the returned coordinate vector.
    coordinate: usize,
    /// Whether local coordinates increase in the negative physical direction.
    reflected: bool,
}

/// Composed spatial transformation and traversal direction for one subcube.
struct Frame {
    /// Local axes, from the least to most significant Gray-code bit.
    axes: SmallVec<[Axis; 8]>,
    /// Reusable buffer for the next signed permutation.
    next: SmallVec<[Axis; 8]>,
    /// Whether scalar order within this subcube runs backwards.
    backwards: bool,
}

impl Frame {
    /// Start with the identity transformation.
    fn new(dimension: u32) -> Self {
        Self {
            axes: (0..dimension as usize)
                .map(|coordinate| Axis {
                    coordinate,
                    reflected: false,
                })
                .collect(),
            next: SmallVec::with_capacity(dimension as usize),
            backwards: false,
        }
    }

    /// Compose the published child transformation with the current frame.
    fn descend<I: Index>(&mut self, rank: I) {
        let low_bit = !(rank & I::one()).is_zero();
        let gray = rank ^ (rank >> 1usize);
        self.next.clear();
        // Start with descending axes, then stably move axes whose rank bit
        // equals the low bit to the front. The permutation maps each new
        // local axis to an old local axis, before physical composition.
        for matches_low in [true, false] {
            for (local, axis) in self.axes.iter().enumerate().rev() {
                let rank_bit = !((rank >> local) & I::one()).is_zero();
                if (rank_bit == low_bit) != matches_low {
                    continue;
                }
                let gray_bit = !((gray >> local) & I::one()).is_zero();
                let reflected = if local == 0 { !gray_bit } else { gray_bit };
                self.next.push(Axis {
                    coordinate: axis.coordinate,
                    reflected: axis.reflected ^ reflected,
                });
            }
        }
        mem::swap(&mut self.axes, &mut self.next);
        // The paper numbers children from one and reverses odd children.
        self.backwards ^= !low_bit;
    }
}

impl<C: Coord, I: Index> SpaceCurve for HarmoniousHilbert<C, I> {
    type Coord = C;
    type Index = I;

    fn name(&self) -> &'static str {
        "Harmonious Hilbert"
    }

    fn info(&self) -> &'static str {
        "Haverkort's face-continuous Hilbert curve in any dimension.\n\
        Uses power-of-two side lengths and visits every cell exactly once.\n\
        On every coordinate face containing the origin, its order agrees\n\
        with the corresponding lower-dimensional Harmonious Hilbert curve."
    }

    fn dimensions(&self) -> u32 {
        self.spec.dimension()
    }

    fn length(&self) -> I {
        self.spec.length()
    }

    fn point(&self, index: I) -> Point<C> {
        debug_assert!(index < self.length(), "index out of bounds");
        let mut coordinates = smallvec![C::zero(); self.dimensions() as usize];
        if self.order == 0 {
            return Point::new(coordinates);
        }
        let mut frame = Frame::new(self.dimensions());
        for level in (0..self.order).rev() {
            let shift = (level * self.dimensions()) as usize;
            let mut rank = (index >> shift) & self.child_mask;
            if frame.backwards {
                rank = rank ^ self.child_mask;
            }
            let gray = rank ^ (rank >> 1usize);
            let side = C::one() << level as usize;
            for (local, axis) in frame.axes.iter().enumerate() {
                let bit = !((gray >> local) & I::one()).is_zero();
                if bit ^ axis.reflected {
                    coordinates[axis.coordinate] = coordinates[axis.coordinate] | side;
                }
            }
            frame.descend(rank);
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
            point.iter().all(|&coordinate| coordinate < self.size()),
            "point coordinate out of bounds"
        );
        if self.order == 0 {
            return I::zero();
        }
        let mut frame = Frame::new(self.dimensions());
        let mut index = I::zero();
        for level in (0..self.order).rev() {
            let mut rank = I::zero();
            let mut rank_bit = false;
            // Decode the Gray code by prefix parity, most significant first.
            for axis in frame.axes.iter().rev() {
                let bit = !((point[axis.coordinate] >> level as usize) & C::one()).is_zero();
                rank_bit ^= bit ^ axis.reflected;
                rank = rank << 1usize;
                if rank_bit {
                    rank = rank | I::one();
                }
            }
            let digit = if frame.backwards {
                rank ^ self.child_mask
            } else {
                rank
            };
            index = (index << self.dimensions() as usize) | digit;
            frame.descend(rank);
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
        for (dimension, order) in [(1, 8), (2, 4), (3, 3), (4, 3), (5, 2), (6, 2), (9, 1)] {
            let curve =
                HarmoniousHilbert::<u32, u64>::from_dimensions(dimension, 1 << order).unwrap();
            assert_eq!(curve.order(), order);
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
            let mut exit = vec![0; dimension as usize];
            exit[dimension as usize - 1] = curve.size() - 1;
            assert_eq!(previous.as_slice(), exit);
        }
    }

    #[test]
    fn matches_published_three_dimensional_transforms() {
        // Literal signed permutations printed in section 5, page 14 of
        // arXiv:1711.04473. These independent fixtures do not use Frame or
        // derive permutations from the production rank-bit rule.
        const TRANSFORMS: [[i8; 3]; 8] = [
            [3, 2, -1],
            [1, 3, 2],
            [3, 1, -2],
            [-2, -1, 3],
            [-2, -1, -3],
            [-3, 1, -2],
            [1, -3, 2],
            [-3, 2, -1],
        ];
        const CHILDREN: [[u32; 3]; 8] = [
            [0, 0, 0],
            [1, 0, 0],
            [1, 1, 0],
            [0, 1, 0],
            [0, 1, 1],
            [1, 1, 1],
            [1, 0, 1],
            [0, 0, 1],
        ];
        let mut fixture = vec![[0; 3]];
        let mut side = 1;
        for _ in 1..=3 {
            let mut refined = Vec::new();
            for (rank, transform) in TRANSFORMS.iter().enumerate() {
                for subrank in 0..fixture.len() {
                    let child = fixture[if rank % 2 == 0 {
                        fixture.len() - 1 - subrank
                    } else {
                        subrank
                    }];
                    let mut point = CHILDREN[rank].map(|bit| bit * side);
                    for (local, &signed_axis) in transform.iter().enumerate() {
                        let physical = signed_axis.unsigned_abs() as usize - 1;
                        point[physical] += if signed_axis < 0 {
                            side - 1 - child[local]
                        } else {
                            child[local]
                        };
                    }
                    refined.push(point);
                }
            }
            side *= 2;
            let curve = HarmoniousHilbert::<u32, u64>::from_dimensions(3, side).unwrap();
            for (index, point) in refined.iter().enumerate() {
                assert_eq!(curve.point(index as u64).as_slice(), point);
                assert_eq!(curve.index(&Point::new(point.to_vec())), index as u64);
            }
            fixture = refined;
        }
    }

    #[test]
    fn every_origin_face_has_the_lower_dimensional_order() {
        for (dimension, order) in [(2, 4), (3, 3), (4, 2), (5, 2), (9, 1)] {
            let size = 1 << order;
            let curve = HarmoniousHilbert::<u32, u64>::from_dimensions(dimension, size).unwrap();
            let lower =
                HarmoniousHilbert::<u32, u64>::from_dimensions(dimension - 1, size).unwrap();
            let expected: Vec<_> = (0..lower.length())
                .map(|i| lower.point(i).to_vec())
                .collect();
            let points: Vec<_> = (0..curve.length()).map(|i| curve.point(i)).collect();
            for axis in 0..dimension as usize {
                let actual: Vec<_> = points
                    .iter()
                    .filter(|point| point[axis] == 0)
                    .map(|point| {
                        let mut face_point = point.to_vec();
                        face_point.remove(axis);
                        face_point
                    })
                    .collect();
                assert_eq!(actual, expected, "{dimension}D origin face {axis}");
            }
        }
    }

    #[test]
    fn refinement_preserves_parent_cells() {
        for dimension in 1..=4 {
            let coarse = HarmoniousHilbert::<u32, u64>::from_dimensions(dimension, 4).unwrap();
            let fine = HarmoniousHilbert::<u32, u64>::from_dimensions(dimension, 8).unwrap();
            for index in 0..fine.length() {
                let parent = Point::new(
                    fine.point(index)
                        .iter()
                        .map(|value| value / 2)
                        .collect::<Vec<_>>(),
                );
                assert_eq!(parent, coarse.point(index >> dimension));
            }
        }
    }

    #[test]
    fn rejects_invalid_shapes_and_unrepresentable_lengths() {
        for (dimension, side) in [(0, 2), (2, 0), (2, 3), (2, 6), (64, 2), (3, 1 << 31)] {
            assert!(HarmoniousHilbert::<u32, u64>::from_dimensions(dimension, side).is_err());
        }
        assert!(HarmoniousHilbert::<u32, u32>::from_dimensions(32, 2).is_err());
        assert!(HarmoniousHilbert::<u32, u128>::from_dimensions(128, 2).is_err());
        assert!(HarmoniousHilbert::<u128, u32>::from_dimensions(1, 1 << 40).is_err());
    }

    #[test]
    fn supports_singletons_and_wide_numeric_types() {
        let singleton = HarmoniousHilbert::<u32, u32>::from_dimensions(128, 1).unwrap();
        assert_eq!(singleton.order(), 0);
        assert_eq!(singleton.length(), 1);
        assert_eq!(singleton.point(0).as_slice(), vec![0; 128]);
        assert_eq!(singleton.index(&singleton.point(0)), 0);

        let narrow = HarmoniousHilbert::<u64, u32>::from_dimensions(31, 2).unwrap();
        for index in [0, 1, 0x1234_5678, narrow.length() - 1] {
            assert_eq!(narrow.index(&narrow.point(index)), index);
        }
        let wide = HarmoniousHilbert::<u32, u128>::from_dimensions(6, 1 << 20).unwrap();
        assert_eq!(wide.length(), 1u128 << 120);
        for index in [0, 1, 1u128 << 100, wide.length() / 3, wide.length() - 1] {
            assert_eq!(wide.index(&wide.point(index)), index);
        }
        let many_axes = HarmoniousHilbert::<u32, u128>::from_dimensions(127, 2).unwrap();
        for index in [
            0,
            1,
            1u128 << 100,
            many_axes.length() / 3,
            many_axes.length() - 1,
        ] {
            assert_eq!(many_axes.index(&many_axes.point(index)), index);
        }
        let line = HarmoniousHilbert::<u128, u128>::from_dimensions(1, 1u128 << 127).unwrap();
        for index in [0, 1, 1u128 << 100, line.length() / 3, line.length() - 1] {
            assert_eq!(line.point(index).as_slice(), &[index]);
            assert_eq!(line.index(&Point::new(vec![index])), index);
        }
    }
}
