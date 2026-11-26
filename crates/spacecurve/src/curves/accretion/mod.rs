//! Center-out 3D curves with optimized coarse routes and Hilbert refinement.
//!
//! The fixed 8³ macro path starts beside the cube center. Corner gates join
//! Hilbert copies without jumps. The optimization is empirical; continuity,
//! coverage, direct inversion, and refinement do not depend on its quality.
//! See `docs/accretion.md` for construction, search provenance, and
//! limitations.

use super::hilbert::Hilbert;
use crate::{
    SpaceCurve, error,
    point::Point,
    spec::GridSpec,
    types::{Coord, Index},
};

/// Frozen, reproducibly searched macro paths encoded as row-major addresses.
mod tables;

/// Three fixed compromises between radial progression and interval locality.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Profile {
    /// Emphasize radial progression in the coarse-route search.
    Radial,
    /// Balance radial progression and multiscale forward locality.
    #[default]
    Balanced,
    /// Give more weight to compact file intervals.
    Compact,
}

impl Profile {
    /// Frozen row-major macro-cell addresses in traversal order.
    fn cells(self) -> &'static [u16; 512] {
        match self {
            Self::Radial => &tables::RADIAL,
            Self::Balanced => &tables::BALANCED,
            Self::Compact => &tables::COMPACT,
        }
    }
}

/// Orientation of one Hilbert child within the macro grid.
#[derive(Clone, Copy, Debug, Default)]
struct Frame {
    /// Macro-cell position on the 8³ grid.
    origin: [u8; 3],
    /// Physical entrance-corner mask, with x in bit zero.
    entrance: u8,
    /// Map each canonical Hilbert coordinate to a physical coordinate.
    axes: [usize; 3],
}

/// A continuous, center-starting 3D curve on power-of-two grids of side ≥ 8.
///
/// Every point is visited once and every consecutive step shares a face.
/// Forward and inverse indexing take O(log(side)) time. Construction stores a
/// fixed 512-entry table, independent of the grid's resolution. The continuous
/// limit starts at the exact center; finite grids start at the nearest voxel
/// `(side/2-1, side/2-1, side/2-1)`. The final endpoint is not constrained.
///
/// This is a research curve, deliberately separate from the app's catalogue:
/// no unrelated 2D traversal is substituted for its 3D-only construction.
#[derive(Debug)]
pub struct Accretion<C: Coord, I: Index> {
    /// Validated complete grid.
    spec: GridSpec<C, I>,
    /// Hilbert traversal inside every macro cell.
    inner: Hilbert<C, I>,
    /// Immutable spatial frames in macro traversal order.
    frames: [Frame; 512],
    /// Row-major macro cell address to traversal rank.
    ranks: [u16; 512],
    /// Selected frozen search result.
    profile: Profile,
}

impl<C: Coord, I: Index> Accretion<C, I> {
    /// Construct the balanced profile on a power-of-two grid with side ≥ 8.
    pub fn new(side: C) -> error::Result<Self> {
        Self::with_profile(side, Profile::Balanced)
    }

    /// Construct a selected, dataset-independent profile.
    pub fn with_profile(side: C, profile: Profile) -> error::Result<Self> {
        let spec = GridSpec::power_of_two(3, side)?;
        if side < C::from(8).expect("eight fits coordinate type") {
            return Err(error::Error::Size(
                "Accretion requires a power-of-two side >= 8".into(),
            ));
        }
        let inner = Hilbert::from_dimensions(3, side >> 3usize)?;
        let cells = profile.cells();
        let mut frames = [Frame::default(); 512];
        let mut ranks = [0; 512];
        let mut entrance = 7u8;
        for (rank, &address) in cells.iter().enumerate() {
            let origin = decode(address);
            let axis = if let Some(&next) = cells.get(rank + 1) {
                let neighbor = decode(next);
                let crossed = (0..3)
                    .find(|&axis| origin[axis] != neighbor[axis])
                    .expect("consecutive macro cells differ on one axis");
                let high = u8::from(neighbor[crossed] > origin[crossed]);
                let exit_axis = if (entrance >> crossed) & 1 == high {
                    (crossed + 1 + rank % 2) % 3
                } else {
                    crossed
                };
                let current_entrance = entrance;
                entrance ^= (1 << exit_axis) ^ (1 << crossed);
                frames[rank].entrance = current_entrance;
                exit_axis
            } else {
                frames[rank].entrance = entrance;
                2
            };
            frames[rank].origin = origin;
            frames[rank].axes = [(axis + 1) % 3, (axis + 2) % 3, axis];
            ranks[usize::from(address)] = rank as u16;
        }
        Ok(Self {
            spec,
            inner,
            frames,
            ranks,
            profile,
        })
    }

    /// Side length along each coordinate axis.
    pub fn size(&self) -> C {
        self.spec.size()
    }

    /// Selected outward/locality compromise.
    pub fn profile(&self) -> Profile {
        self.profile
    }
}

/// Decode one of the 512 macro-cell addresses.
fn decode(address: u16) -> [u8; 3] {
    [
        (address % 8) as u8,
        ((address / 8) % 8) as u8,
        (address / 64) as u8,
    ]
}

impl<C: Coord, I: Index> SpaceCurve for Accretion<C, I> {
    type Coord = C;
    type Index = I;

    fn name(&self) -> &'static str {
        "Accretion"
    }

    fn info(&self) -> &'static str {
        "Center-out 3D research curve with soft radial progression.\n\
         An optimized 8³ route joins Hilbert subcurves without jumps.\n\
         Powers of two >= 8; exact forward/inverse indexing and nested refinement."
    }

    fn dimensions(&self) -> u32 {
        3
    }

    fn length(&self) -> I {
        self.spec.length()
    }

    fn point(&self, index: I) -> Point<C> {
        debug_assert!(index < self.length(), "index out of bounds");
        let rank = (index / self.inner.length())
            .to_usize()
            .expect("macro rank is below 512");
        let frame = &self.frames[rank];
        let local = self.inner.point(index % self.inner.length());
        let side = self.size() >> 3usize;
        let mut point = [C::zero(); 3];
        for canonical in 0..3 {
            let physical = frame.axes[canonical];
            let coordinate = if (frame.entrance >> physical) & 1 == 0 {
                local[canonical]
            } else {
                side - C::one() - local[canonical]
            };
            let origin =
                C::from(frame.origin[physical]).expect("macro origin fits coordinate type");
            point[physical] = origin * side + coordinate;
        }
        Point::new(point.as_slice())
    }

    fn index(&self, point: &Point<C>) -> I {
        debug_assert_eq!(point.len(), 3, "point dimension mismatch");
        debug_assert!(
            point.iter().all(|&x| x < self.size()),
            "point out of bounds"
        );
        let side = self.size() >> 3usize;
        let macro_point = [0, 1, 2].map(|axis| {
            (point[axis] / side)
                .to_usize()
                .expect("macro coordinate is below eight")
        });
        let address = macro_point[0] + 8 * macro_point[1] + 64 * macro_point[2];
        let rank = self.ranks[address];
        let frame = &self.frames[usize::from(rank)];
        let mut local = [C::zero(); 3];
        for (canonical, coordinate) in local.iter_mut().enumerate() {
            let physical = frame.axes[canonical];
            *coordinate = point[physical] % side;
            if (frame.entrance >> physical) & 1 != 0 {
                *coordinate = side - C::one() - *coordinate;
            }
        }
        I::from(rank).expect("macro rank fits index type") * self.inner.length()
            + self.inner.index(&Point::new(local.as_slice()))
    }
}

#[cfg(test)]
mod tests {
    use std::mem;

    use super::*;

    /// Apply one rigid cube symmetry to a voxel on the 8³ macro grid.
    fn cube_symmetry(point: &Point<u32>, axes: [usize; 3], reflection: u8) -> Point<u32> {
        let transformed = axes
            .iter()
            .enumerate()
            .map(|(physical, &axis)| {
                if reflection & (1 << physical) == 0 {
                    point[axis]
                } else {
                    7 - point[axis]
                }
            })
            .collect::<Vec<_>>();
        Point::new(transformed)
    }

    #[test]
    fn all_profiles_are_centered_bijections_with_face_adjacent_steps() {
        for profile in [Profile::Radial, Profile::Balanced, Profile::Compact] {
            for side in [8u32, 16, 32] {
                let curve = Accretion::<u32, u64>::with_profile(side, profile).unwrap();
                assert_eq!(&*curve.point(0), &[side / 2 - 1; 3]);
                let mut seen = vec![false; curve.length() as usize];
                let mut previous: Option<Point<u32>> = None;
                for rank in 0..curve.length() {
                    let p = curve.point(rank);
                    assert!(p.iter().all(|&x| x < side));
                    let address = (p[0] + side * (p[1] + side * p[2])) as usize;
                    assert!(!mem::replace(&mut seen[address], true));
                    assert_eq!(curve.index(&p), rank);
                    if let Some(prev) = previous {
                        assert_eq!(
                            prev.iter()
                                .zip(p.iter())
                                .map(|(a, b)| a.abs_diff(*b))
                                .sum::<u32>(),
                            1
                        );
                    }
                    previous = Some(p);
                }
                assert!(seen.iter().all(|&x| x));
            }
        }
    }

    #[test]
    fn refinement_keeps_each_group_of_eight_in_its_parent_cell() {
        for profile in [Profile::Radial, Profile::Balanced, Profile::Compact] {
            for side in [8, 16] {
                let coarse = Accretion::<u32, u64>::with_profile(side, profile).unwrap();
                let fine = Accretion::<u32, u64>::with_profile(side * 2, profile).unwrap();
                for rank in 0..fine.length() {
                    let parent: Vec<_> = fine.point(rank).iter().map(|x| x / 2).collect();
                    assert_eq!(&*coarse.point(rank / 8), parent.as_slice());
                }
            }
        }
    }

    #[test]
    fn bounds_and_wide_indices_do_not_depend_on_enumerating_the_grid() {
        for side in [0, 1, 2, 4, 7, 9, 12] {
            assert!(Accretion::<u32, u64>::new(side).is_err());
        }
        assert!(Accretion::<u64, u128>::new(1 << 43).is_err());
        let curve = Accretion::<u64, u128>::new(1 << 40).unwrap();
        assert_eq!(curve.length(), 1 << 120);
        for rank in [0, 1, (1 << 119) + 1234567, curve.length() - 1] {
            assert_eq!(curve.index(&curve.point(rank)), rank);
        }
        let narrow_index = Accretion::<u128, u32>::new(1024).unwrap();
        for rank in [0, 1, (1 << 29) + 12345, narrow_index.length() - 1] {
            assert_eq!(narrow_index.index(&narrow_index.point(rank)), rank);
        }
    }

    /// The searched orders are not rigidly transformed, reversed, or cyclically
    /// shifted copies of these grid-native reference traversals.
    #[test]
    fn macro_paths_differ_from_reference_curves_under_cube_symmetries() {
        let permutations = [
            [0, 1, 2],
            [0, 2, 1],
            [1, 0, 2],
            [1, 2, 0],
            [2, 0, 1],
            [2, 1, 0],
        ];
        for profile in [Profile::Radial, Profile::Balanced, Profile::Compact] {
            let candidate = Accretion::<u32, u64>::with_profile(8, profile).unwrap();
            let points: Vec<_> = (0..candidate.length())
                .map(|rank| candidate.point(rank))
                .collect();
            for name in [
                "hilbert",
                "harmonious-hilbert",
                "moore",
                "onion",
                "hcurve",
                "zorder",
                "scan",
            ] {
                let reference = crate::curve_from_name(name, 3, 8).unwrap();
                for axes in permutations {
                    for reflection in 0..8 {
                        let ranks: Vec<_> = points
                            .iter()
                            .map(|point| reference.index(&cube_symmetry(point, axes, reflection)))
                            .collect();
                        for step in [1, candidate.length() - 1] {
                            assert!(
                                ranks
                                    .windows(2)
                                    .any(|pair| (pair[0] + step) % candidate.length() != pair[1]),
                                "{profile:?} equivalent to {name}"
                            );
                        }
                    }
                }
            }
        }
    }
}
