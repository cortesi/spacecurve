//! Shared direct indexing for the ternary Peano families and Loom.
//!
//! Child permutations of the Peano families follow section 6 of Haverkort's
//! survey, <https://arxiv.org/abs/1711.04473>. All five curves share the
//! reflected ternary Gray-code traversal and gate reflections. Only the child
//! axis orders differ.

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

/// Child-axis permutation, kept internal to the concrete families.
#[derive(Clone, Copy, Debug)]
pub(super) enum Rule {
    /// Keep the parent's fastest-first axis order.
    Peano,
    /// Reverse the parent's axis order in every child.
    Coil,
    /// Reverse the axis order at even zero-based child ranks.
    HalfCoil,
    /// Keep trit-two axes first, then reverse the remaining axes.
    Meurthe,
    /// Make each axis fastest once per cycle of `dimension` levels, with the
    /// child trit choosing among the unused axes.
    Loom,
}

impl Rule {
    /// Display name of the concrete curve.
    fn name(self) -> &'static str {
        match self {
            Self::Peano => "Peano",
            Self::Coil => "Coil",
            Self::HalfCoil => "Half-coil",
            Self::Meurthe => "Meurthe",
            Self::Loom => "Loom",
        }
    }

    /// Description of the concrete permutation rule.
    fn info(self) -> &'static str {
        match self {
            Self::Peano => {
                "Peano's ternary curve with the same axis order in every child.\n\
                Visits every grid cell once with face-adjacent steps in any dimension.\n\
                Side lengths are powers of three, with direct point and index lookup.\n\
                Follows the Peano construction in Haverkort's survey, section 6."
            }
            Self::Coil => {
                "A ternary Peano-family curve that reverses axis order in every child.\n\
                Visits every grid cell once with face-adjacent steps in any dimension.\n\
                Side lengths are powers of three, with direct point and index lookup.\n\
                Follows the Coil construction in Haverkort's survey, section 6."
            }
            Self::HalfCoil => {
                "A ternary Peano-family curve that reverses axis order in alternating children.\n\
                Visits every grid cell once with face-adjacent steps in any dimension.\n\
                Side lengths are powers of three, with direct point and index lookup.\n\
                Follows the Half-coil construction in Haverkort's survey, section 6."
            }
            Self::Meurthe => {
                "A ternary Peano-family curve with child-dependent axis permutations.\n\
                Visits every grid cell once with face-adjacent steps in any dimension.\n\
                Side lengths are powers of three, with direct point and index lookup.\n\
                Follows the Meurthe construction in Haverkort's survey, section 6."
            }
            Self::Loom => {
                "A ternary curve with address-sensitive, balanced axis roles.\n\
                Every axis is fastest once per dimension-level cycle on every branch.\n\
                Visits each cell exactly once with face-adjacent steps; supports exact\n\
                rank-based regridding between equal-sized data sets in any dimensions.\n\
                Axis-role balance does not imply equal direction counts or optimal locality."
            }
        }
    }
}

/// Validated shape and direct indexing state shared by the concrete curves.
#[derive(Debug)]
pub(super) struct Ternary<C: Coord, I: Index> {
    /// Validated shape and index capacity.
    spec: GridSpec<C, I>,
    /// Number of ternary subdivision levels.
    order: u32,
    /// Number of children per cube; one for a singleton grid.
    radix: I,
    /// Child permutation for the concrete family.
    rule: Rule,
}

/// Validate a power-of-three grid and derive its ternary order and the number
/// of children per cube (one for a singleton grid).
fn grid_layout<C: Coord, I: Index>(
    dimension: u32,
    size: C,
    name: &str,
) -> error::Result<(GridSpec<C, I>, u32, I)> {
    let spec = GridSpec::new(dimension, size)?;
    let three = C::from(3).expect("three fits coordinate type");
    let mut remaining = size;
    let mut order = 0;
    while remaining > C::one() && (remaining % three).is_zero() {
        remaining = remaining / three;
        order += 1;
    }
    if remaining != C::one() {
        return Err(Error::Size(format!("{name} size must be a power of three")));
    }
    let radix = if order == 0 {
        I::one()
    } else {
        ops::checked_pow(I::from(3).expect("three fits index type"), dimension)
            .expect("child count fits validated curve length")
    };
    Ok((spec, order, radix))
}

impl<C: Coord, I: Index> Ternary<C, I> {
    /// Construct a `size^dimension` curve, with `size = 3^order`, including
    /// one.
    pub(super) fn from_dimensions(dimension: u32, size: C, rule: Rule) -> error::Result<Self> {
        let (spec, order, radix) = grid_layout(dimension, size, rule.name())?;
        Ok(Self {
            spec,
            order,
            radix,
            rule,
        })
    }

    /// Number of ternary subdivision levels.
    pub(super) fn order(&self) -> u32 {
        self.order
    }

    /// Side length per axis.
    pub(super) fn size(&self) -> C {
        self.spec.size()
    }
}

/// Define a public curve type that wraps [`Ternary`] with a fixed [`Rule`],
/// with its constructor, accessors, `SpaceCurve` impl, and registry
/// validator.
macro_rules! ternary_curve {
    ($(#[$meta:meta])* $name:ident, $rule:expr) => {
        $(#[$meta])*
        ///
        /// Forward and inverse lookups take `O(dimension * order)` time and
        /// `O(dimension)` working memory. They do not enumerate or store the
        /// grid.
        #[derive(Debug)]
        pub struct $name<C: Coord, I: Index> {
            /// Shared validated shape and direct indexing state.
            inner: $crate::curves::ternary::Ternary<C, I>,
        }

        /// Validate the shared registry and constructor constraints.
        pub(crate) fn grid_spec<C: Coord, I: Index>(
            dimension: u32,
            size: C,
        ) -> $crate::error::Result<$crate::spec::GridSpec<C, I>> {
            $crate::curves::ternary::grid_spec(dimension, size, $rule)
        }

        impl<C: Coord, I: Index> $name<C, I> {
            /// Construct a `size^dimension` curve, with `size = 3^order`,
            /// including one.
            pub fn from_dimensions(dimension: u32, size: C) -> $crate::error::Result<Self> {
                Ok(Self {
                    inner: $crate::curves::ternary::Ternary::from_dimensions(
                        dimension, size, $rule,
                    )?,
                })
            }

            /// Number of ternary subdivision levels.
            pub fn order(&self) -> u32 {
                self.inner.order()
            }

            /// Side length per axis.
            pub fn size(&self) -> C {
                self.inner.size()
            }
        }

        impl<C: Coord, I: Index> $crate::SpaceCurve for $name<C, I> {
            type Coord = C;
            type Index = I;

            fn name(&self) -> &'static str {
                self.inner.name()
            }

            fn info(&self) -> &'static str {
                self.inner.info()
            }

            fn dimensions(&self) -> u32 {
                self.inner.dimensions()
            }

            fn length(&self) -> I {
                self.inner.length()
            }

            fn point(&self, index: I) -> $crate::point::Point<C> {
                self.inner.point(index)
            }

            fn index(&self, point: &$crate::point::Point<C>) -> I {
                self.inner.index(point)
            }
        }
    };
}
pub(super) use ternary_curve;

/// Validate the shared registry and constructor constraints of `rule`.
pub(super) fn grid_spec<C: Coord, I: Index>(
    dimension: u32,
    size: C,
    rule: Rule,
) -> error::Result<GridSpec<C, I>> {
    Ok(grid_layout(dimension, size, rule.name())?.0)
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
    /// Loom only: whether each physical axis has been fastest in the current
    /// cycle of `dimension` levels, indexed by coordinate.
    used: SmallVec<[bool; 8]>,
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
            used: smallvec![false; dimension as usize],
        }
    }

    /// Match the gates, then apply the family's child axis permutation.
    fn descend(&mut self, rule: Rule) {
        let odd = self
            .axes
            .iter()
            .fold(false, |odd, axis| odd ^ (axis.digit == 1));
        for axis in &mut self.axes {
            axis.reversed ^= odd ^ (axis.digit == 1);
        }
        match rule {
            Rule::Peano => {}
            Rule::Coil => self.axes.reverse(),
            Rule::HalfCoil => {
                // In base three, rank parity is the parity of its trit sum.
                // Odd one-based child indices are even zero-based ranks.
                if !odd {
                    self.axes.reverse();
                }
            }
            Rule::Meurthe => {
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
            Rule::Loom => {
                self.used[self.axes[0].coordinate] = true;
                if self.used.iter().all(|&used| used) {
                    self.used.fill(false);
                }
                // Stable ties preserve the parent's axis order. Used axes
                // cannot win until the cycle resets; the trit chooses among
                // the unused axes.
                let used = &self.used;
                self.axes
                    .sort_by_key(|axis| (used[axis.coordinate], axis.digit));
            }
        }
    }
}

impl<C: Coord, I: Index> SpaceCurve for Ternary<C, I> {
    type Coord = C;
    type Index = I;

    fn name(&self) -> &'static str {
        self.rule.name()
    }

    fn info(&self) -> &'static str {
        self.rule.info()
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
            frame.descend(self.rule);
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
            frame.descend(self.rule);
        }
        index
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    const RULES: [Rule; 5] = [
        Rule::Peano,
        Rule::Coil,
        Rule::HalfCoil,
        Rule::Meurthe,
        Rule::Loom,
    ];

    #[test]
    fn exhaustive_bijection_and_face_adjacency() {
        for rule in RULES {
            for (dimension, order) in [(1, 4), (2, 4), (3, 3), (4, 2), (5, 2), (6, 1), (9, 1)] {
                let side = 3u32.pow(order);
                let curve = Ternary::<u32, u64>::from_dimensions(dimension, side, rule).unwrap();
                assert_eq!(curve.order(), order);
                assert_eq!(curve.size(), side);
                assert_eq!(curve.length(), u64::from(side).pow(dimension));
                let mut seen = HashSet::new();
                let mut previous = curve.point(0);
                for index in 0..curve.length() {
                    let point = curve.point(index);
                    assert!(point.iter().all(|&value| value < side));
                    assert!(
                        seen.insert(point.to_vec()),
                        "duplicate in {rule:?} {dimension}D at {index}"
                    );
                    assert_eq!(
                        curve.index(&point),
                        index,
                        "{rule:?} {dimension}D at {index}"
                    );
                    if index > 0 {
                        let distance: u32 = point
                            .iter()
                            .zip(previous.iter())
                            .map(|(a, b)| a.abs_diff(*b))
                            .sum();
                        assert_eq!(distance, 1, "{rule:?} {dimension}D at {index}");
                    }
                    previous = point;
                }
                assert_eq!(seen.len() as u64, curve.length());
                assert_eq!(curve.point(0).as_slice(), vec![0; dimension as usize]);
                assert_eq!(previous.as_slice(), vec![side - 1; dimension as usize]);
            }
        }
    }

    #[test]
    fn refinement_preserves_parent_cells_and_rank_blocks() {
        for rule in RULES {
            for (dimension, side) in [(1, 9), (2, 9), (3, 9), (4, 3), (5, 3)] {
                let coarse = Ternary::<u32, u64>::from_dimensions(dimension, side, rule).unwrap();
                let fine = Ternary::<u32, u64>::from_dimensions(dimension, side * 3, rule).unwrap();
                let children = 3u64.pow(dimension);
                for index in 0..fine.length() {
                    let parent = Point::new(
                        fine.point(index)
                            .iter()
                            .map(|value| value / 3)
                            .collect::<Vec<_>>(),
                    );
                    assert_eq!(
                        parent,
                        coarse.point(index / children),
                        "{rule:?} at {index}"
                    );
                    assert_eq!(coarse.index(&parent), index / children);
                }
            }
        }
    }

    #[test]
    fn guards_invalid_sizes_and_index_capacity() {
        for rule in RULES {
            for (dimension, side) in [(0, 3), (2, 0), (2, 2), (2, 6), (2, 10), (41, 3)] {
                assert!(Ternary::<u32, u64>::from_dimensions(dimension, side, rule).is_err());
            }
            assert!(Ternary::<u64, u32>::from_dimensions(1, 3u64.pow(21), rule).is_err());
            assert!(Ternary::<u32, u32>::from_dimensions(21, 3, rule).is_err());
            assert!(Ternary::<u128, u64>::from_dimensions(1, 3u128.pow(41), rule).is_err());
            assert!(Ternary::<u128, u128>::from_dimensions(81, 3, rule).is_err());
            assert!(Ternary::<u32, u64>::from_dimensions(0, 1, rule).is_err());
        }
    }

    #[test]
    fn singleton_does_not_require_child_radix_to_fit() {
        for rule in RULES {
            let singleton = Ternary::<u32, u32>::from_dimensions(100, 1, rule).unwrap();
            assert_eq!(singleton.order(), 0);
            assert_eq!(singleton.length(), 1);
            assert_eq!(singleton.point(0).as_slice(), vec![0; 100]);
            assert_eq!(singleton.index(&singleton.point(0)), 0);
        }
    }

    #[test]
    fn narrow_and_wide_types_keep_direct_lookup_exact() {
        for rule in RULES {
            let narrow = Ternary::<u32, u32>::from_dimensions(4, 3u32.pow(5), rule).unwrap();
            for index in [0, 1, narrow.length() / 2, narrow.length() - 1] {
                assert_eq!(narrow.index(&narrow.point(index)), index, "{rule:?}");
            }
            let wide = Ternary::<u64, u128>::from_dimensions(3, 3u64.pow(21), rule).unwrap();
            assert!(wide.length() > u128::from(u64::MAX));
            for index in [
                0,
                1,
                wide.length() / 2,
                wide.length() - 2,
                wide.length() - 1,
            ] {
                assert_eq!(wide.index(&wide.point(index)), index, "{rule:?}");
            }
            let many_axes = Ternary::<u32, u128>::from_dimensions(80, 3, rule).unwrap();
            for index in [0, 1, many_axes.length() / 2, many_axes.length() - 1] {
                assert_eq!(many_axes.index(&many_axes.point(index)), index, "{rule:?}");
            }
            let very_wide = Ternary::<u128, u128>::from_dimensions(1, 3u128.pow(80), rule).unwrap();
            for index in [0, 1, very_wide.length() / 2, very_wide.length() - 1] {
                assert_eq!(very_wide.point(index)[0], index);
                assert_eq!(very_wide.index(&very_wide.point(index)), index, "{rule:?}");
            }
        }
    }

    /// Exercise conversions with every supported coordinate/index type pair.
    fn check_numeric_pair<C: Coord, I: Index>(rule: Rule) {
        let side = C::from(9).unwrap();
        let curve = Ternary::<C, I>::from_dimensions(3, side, rule).unwrap();
        for rank in 0..729 {
            let index = I::from(rank).unwrap();
            let point = curve.point(index);
            assert_eq!(curve.index(&point), index, "{rule:?} at {rank}");
            assert!(point.iter().all(|&value| value < side));
        }
    }

    #[test]
    fn all_supported_coordinate_and_index_pairs() {
        for rule in RULES {
            check_numeric_pair::<u32, u32>(rule);
            check_numeric_pair::<u32, u64>(rule);
            check_numeric_pair::<u32, u128>(rule);
            check_numeric_pair::<u64, u32>(rule);
            check_numeric_pair::<u64, u64>(rule);
            check_numeric_pair::<u64, u128>(rule);
            check_numeric_pair::<u128, u32>(rule);
            check_numeric_pair::<u128, u64>(rule);
            check_numeric_pair::<u128, u128>(rule);
        }
    }

    #[test]
    fn loom_balances_axis_roles_in_root_aligned_cycles_on_every_branch() {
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
                            next: SmallVec::new(),
                            used: frame.used.clone(),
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
                        child.descend(Rule::Loom);
                        // Reflections do not affect scheduling. Collapse
                        // equivalent states.
                        let order: Vec<_> = child.axes.iter().map(|axis| axis.coordinate).collect();
                        let key = (order, child.used.clone());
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
    fn half_coil_reverses_even_zero_based_children() {
        for digits in [[0, 0, 0], [1, 0, 0], [2, 0, 0], [1, 1, 0], [1, 2, 1]] {
            let mut frame = Frame::new(3);
            let rank: u32 = digits
                .iter()
                .enumerate()
                .map(|(slot, &digit)| u32::from(digit) * 3u32.pow(slot as u32))
                .sum();
            for (axis, digit) in frame.axes.iter_mut().zip(digits) {
                axis.digit = digit;
            }
            frame.descend(Rule::HalfCoil);
            let expected = if rank.is_multiple_of(2) {
                [2, 1, 0]
            } else {
                [0, 1, 2]
            };
            assert_eq!(
                frame
                    .axes
                    .iter()
                    .map(|axis| axis.coordinate)
                    .collect::<Vec<_>>(),
                expected,
                "rank {rank}"
            );
        }
    }
}
