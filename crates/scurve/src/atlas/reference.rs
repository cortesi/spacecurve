//! Published ternary reference constructions for reproducible atlas
//! comparisons.
//!
//! Haverkort, arXiv:1711.04473, section 6, specifies the four Peano families.
//! Jaffer, arXiv:1402.1807, equations 27 and 28, specifies cyclic precession.
//! Axis slots here run fastest first; Jaffer's output-coordinate rotation is
//! inverted when expressed as an input-axis permutation.

/// A reference rule for orienting children of a ternary serpentine kernel.
#[derive(Clone, Copy, Debug)]
pub(super) enum Family {
    /// Peano's fixed axis order.
    Peano,
    /// Reverse the axes in every child.
    Coil,
    /// Reverse axes in even-numbered children (ranks are zero-based).
    HalfCoil,
    /// Move trit-two axes first and reverse the remaining axes.
    Meurthe,
    /// Jaffer's precession by child rank plus one.
    Jaffer,
    /// Jaffer's near-isotropic precession by child rank.
    JafferNear,
}

impl Family {
    /// All reference rules included in the atlas and distinction checks.
    pub(super) const ALL: [Self; 6] = [
        Self::Peano,
        Self::Coil,
        Self::HalfCoil,
        Self::Meurthe,
        Self::Jaffer,
        Self::JafferNear,
    ];

    /// Stable identifier and readable name.
    pub(super) fn names(self) -> (&'static str, &'static str) {
        match self {
            Self::Peano => ("peano", "Peano"),
            Self::Coil => ("coil", "Coil"),
            Self::HalfCoil => ("half-coil", "Half-coil"),
            Self::Meurthe => ("meurthe", "Meurthe"),
            Self::Jaffer => ("jaffer", "Jaffer precessing"),
            Self::JafferNear => ("jaffer-near", "Jaffer near-isotropic"),
        }
    }

    /// Produce an entire bounded grid using the published recursive rule.
    pub(super) fn points(self, dimension: u32, order: u32) -> Vec<Vec<u32>> {
        let size = 3u32.pow(order);
        let mut output = Vec::with_capacity(size.pow(dimension) as usize);
        let frame = Cell {
            origin: vec![0; dimension as usize],
            axes: (0..dimension as usize).collect(),
            signs: vec![1; dimension as usize],
        };
        self.visit(order, &frame, &mut output);
        output
    }

    /// Emit recursively, keeping integer origins at the child's entry corner.
    fn visit(self, order: u32, cell: &Cell, output: &mut Vec<Vec<u32>>) {
        if order == 0 {
            output.push(
                cell.origin
                    .iter()
                    .map(|&value| u32::try_from(value).expect("valid grid coordinate"))
                    .collect(),
            );
            return;
        }
        let dimension = cell.axes.len();
        let side = 3i32.pow(order - 1);
        for rank in 0..3usize.pow(dimension as u32) {
            let mut remaining = rank;
            let mut digits = vec![0; dimension];
            for digit in &mut digits {
                *digit = (remaining % 3) as i32;
                remaining /= 3;
            }
            let mut child = cell.clone();
            let parity: i32 = digits.iter().sum::<i32>() % 2;
            let mut higher_parity = 0;
            for slot in (0..dimension).rev() {
                let axis = cell.axes[slot];
                let digit = digits[slot];
                let position = if higher_parity == 0 { digit } else { 2 - digit };
                higher_parity ^= digit % 2;
                child.origin[axis] += cell.signs[axis] * position * side;
                if parity ^ (digit % 2) != 0 {
                    child.origin[axis] += cell.signs[axis] * (side - 1);
                    child.signs[axis] *= -1;
                }
            }
            self.permute(&mut child.axes, &digits, rank);
            self.visit(order - 1, &child, output);
        }
    }

    /// Apply a published child permutation to the parent's fastest-first axes.
    fn permute(self, axes: &mut Vec<usize>, digits: &[i32], rank: usize) {
        match self {
            Self::Peano => {}
            Self::Coil => axes.reverse(),
            Self::HalfCoil => {
                if rank.is_multiple_of(2) {
                    axes.reverse();
                }
            }
            Self::Meurthe => {
                *axes = (0..axes.len())
                    .filter(|&slot| digits[slot] == 2)
                    .chain((0..axes.len()).rev().filter(|&slot| digits[slot] != 2))
                    .map(|slot| axes[slot])
                    .collect();
            }
            Self::Jaffer | Self::JafferNear => {
                let offset = usize::from(matches!(self, Self::Jaffer));
                let shift = (rank + offset) % axes.len();
                axes.rotate_right(shift);
            }
        }
    }
}

/// A signed, permuted recursive cell with physical-coordinate entry origin.
#[derive(Clone)]
struct Cell {
    /// Entry point in final-grid integer coordinates.
    origin: Vec<i32>,
    /// Physical axes ordered fastest first.
    axes: Vec<usize>,
    /// Direction signs indexed by physical axis.
    signs: Vec<i32>,
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use spacecurve::{SpaceCurve, curve_from_name, curves::loom::Loom, point::Point};

    use super::*;

    #[test]
    fn standard_ternary_curves_match_independent_recursive_references() {
        for (key, family) in [
            ("peano", Family::Peano),
            ("coil", Family::Coil),
            ("half-coil", Family::HalfCoil),
            ("meurthe", Family::Meurthe),
        ] {
            for (dimension, order) in [(1, 0), (1, 4), (2, 4), (3, 3), (4, 2), (5, 2)] {
                let curve = curve_from_name(key, dimension, 3u32.pow(order)).unwrap();
                let reference = family.points(dimension, order);
                assert_eq!(curve.length(), reference.len() as u64);
                for (rank, coordinates) in reference.iter().enumerate() {
                    let point = Point::new(coordinates.clone());
                    assert_eq!(
                        curve.point(rank as u64),
                        point,
                        "{key} {dimension}D at {rank}"
                    );
                    assert_eq!(
                        curve.index(&point),
                        rank as u64,
                        "{key} {dimension}D at {rank}"
                    );
                }
            }
        }
    }

    /// Test every signed coordinate permutation and optional rank reversal.
    fn equivalent(left: &[Vec<u32>], right: &[Vec<u32>], side: u32) -> bool {
        let dimension = left[0].len();
        let permutations: Vec<Vec<usize>> = if dimension == 2 {
            vec![vec![0, 1], vec![1, 0]]
        } else {
            vec![
                vec![0, 1, 2],
                vec![0, 2, 1],
                vec![1, 0, 2],
                vec![1, 2, 0],
                vec![2, 0, 1],
                vec![2, 1, 0],
            ]
        };
        for axes in permutations {
            for mask in 0..1 << dimension {
                for reverse in [false, true] {
                    let matches = left.iter().enumerate().all(|(index, point)| {
                        let other = &right[if reverse {
                            right.len() - 1 - index
                        } else {
                            index
                        }];
                        (0..dimension).all(|axis| {
                            let value = other[axes[axis]];
                            point[axis]
                                == if mask & (1 << axis) == 0 {
                                    value
                                } else {
                                    side - 1 - value
                                }
                        })
                    });
                    if matches {
                        return true;
                    }
                }
            }
        }
        false
    }

    #[test]
    fn distinct_from_published_ternary_rules_under_all_cube_symmetries() {
        for (dimension, order) in [(2, 3), (3, 2)] {
            let side = 3u32.pow(order);
            let curve = Loom::<u32, u64>::from_dimensions(dimension, side).unwrap();
            let points: Vec<_> = (0..curve.length())
                .map(|index| curve.point(index).to_vec())
                .collect();
            for family in Family::ALL {
                let reference = family.points(dimension, order);
                assert_eq!(reference.iter().collect::<HashSet<_>>().len(), points.len());
                assert!(reference.windows(2).all(|pair| {
                    pair[0]
                        .iter()
                        .zip(&pair[1])
                        .map(|(a, b)| a.abs_diff(*b))
                        .sum::<u32>()
                        == 1
                }));
                assert!(
                    !equivalent(&points, &reference, side),
                    "equivalent to {family:?} in {dimension}D"
                );
            }
        }
    }

    #[test]
    fn loom_is_not_a_single_rule_at_scale_three() {
        let coarse = Loom::<u32, u64>::from_dimensions(2, 9).unwrap();
        let fine = Loom::<u32, u64>::from_dimensions(2, 27).unwrap();
        let root: Vec<_> = (0..81).map(|rank| coarse.point(rank).to_vec()).collect();
        let child: Vec<_> = (0..81).map(|rank| fine.point(rank).to_vec()).collect();
        assert_eq!(root, Family::Coil.points(2, 2));
        assert!(!equivalent(&root, &child, 9));
    }

    #[test]
    fn reference_step_counts_match_jaffer_equation_28() {
        let points = Family::Jaffer.points(2, 2);
        let horizontal = points
            .windows(2)
            .filter(|pair| pair[0][0] != pair[1][0])
            .count();
        assert_eq!(horizontal, 40);
        assert_eq!(points.len() - 1 - horizontal, 40);
        let points = Family::Jaffer.points(3, 2);
        let mut counts: Vec<_> = (0..3)
            .map(|axis| {
                points
                    .windows(2)
                    .filter(|pair| pair[0][axis] != pair[1][axis])
                    .count()
            })
            .collect();
        counts.sort_unstable();
        assert_eq!(counts, [236, 240, 252]);
    }
}
