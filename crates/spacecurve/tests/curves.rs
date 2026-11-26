//! Exhaustive checks of the properties each registered curve claims, plus
//! fixed Onion orderings.

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use spacecurve::{
        DefaultCoord, DefaultCurve, DefaultIndex, SpaceCurve, curve_from_name,
        curves::onion::OnionCurve, error, point::Point, registry,
    };

    /// How consecutive points of a curve relate on one grid.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Steps {
        /// Some consecutive points are not grid neighbours.
        Jumps,
        /// Every consecutive pair of points shares a face.
        Continuous,
        /// Continuous, and the last point also neighbours the first.
        Cyclic,
    }

    use Steps::{Continuous, Cyclic, Jumps};

    /// One checked grid: `(dimension, side, steps)`.
    type Grid = (u32, u32, Steps);

    /// The grids each curve is checked on. Side-2 grids are omitted where
    /// they would trivially close a cycle.
    ///
    /// Every registered curve must appear here, so a new curve cannot skip
    /// these checks.
    const CLAIMS: &[(&str, &[Grid])] = &[
        (
            "hilbert",
            &[
                (1, 8, Continuous),
                (2, 16, Continuous),
                (3, 8, Continuous),
                (4, 4, Continuous),
                (5, 4, Continuous),
            ],
        ),
        (
            "scan",
            &[
                (1, 7, Continuous),
                (2, 10, Continuous),
                (3, 5, Continuous),
                (4, 3, Continuous),
            ],
        ),
        (
            "zorder",
            &[
                (1, 8, Continuous),
                (2, 8, Jumps),
                (3, 4, Jumps),
                (4, 2, Jumps),
            ],
        ),
        (
            "hcurve",
            &[
                (2, 16, Cyclic),
                (3, 8, Cyclic),
                (4, 4, Cyclic),
                (5, 2, Cyclic),
            ],
        ),
        (
            "onion",
            &[
                (2, 5, Continuous),
                (2, 8, Continuous),
                (3, 4, Jumps),
                (4, 3, Jumps),
            ],
        ),
        (
            "hairyonion",
            &[
                (1, 6, Continuous),
                (2, 7, Continuous),
                (3, 4, Continuous),
                (4, 3, Continuous),
            ],
        ),
        (
            "gray",
            &[
                (1, 4, Jumps),
                (2, 4, Jumps),
                (3, 4, Jumps),
                (4, 2, Cyclic),
            ],
        ),
        (
            "loom",
            &[
                (1, 27, Continuous),
                (2, 27, Continuous),
                (3, 9, Continuous),
                (6, 3, Continuous),
            ],
        ),
        (
            "meurthe",
            &[(1, 27, Continuous), (2, 27, Continuous), (3, 9, Continuous)],
        ),
        (
            "peano",
            &[(1, 27, Continuous), (2, 27, Continuous), (3, 9, Continuous)],
        ),
        (
            "coil",
            &[(1, 27, Continuous), (2, 27, Continuous), (3, 9, Continuous)],
        ),
        (
            "half-coil",
            &[(1, 27, Continuous), (2, 27, Continuous), (3, 9, Continuous)],
        ),
        (
            "harmonious-hilbert",
            &[
                (1, 8, Continuous),
                (2, 16, Continuous),
                (3, 8, Continuous),
                (4, 4, Continuous),
            ],
        ),
        (
            "moore",
            &[
                (2, 16, Cyclic),
                (3, 8, Cyclic),
                (4, 4, Cyclic),
                (6, 2, Cyclic),
            ],
        ),
    ];

    /// Manhattan distance between two points.
    fn manhattan(a: &Point<DefaultCoord>, b: &Point<DefaultCoord>) -> u32 {
        a.iter().zip(b.iter()).map(|(x, y)| x.abs_diff(*y)).sum()
    }

    /// Check bijection and the claimed step behaviour on every point.
    fn check(curve: &DefaultCurve, side: u32, steps: Steps, label: &str) {
        let mut seen = HashSet::new();
        let mut jumps = 0;
        let mut previous: Option<Point<DefaultCoord>> = None;
        for index in 0..curve.length() {
            let point = curve.point(index);
            assert!(
                point.iter().all(|&x| x < side),
                "{label}: {point:?} out of range"
            );
            assert!(seen.insert(point.to_vec()), "{label}: {point:?} repeats");
            assert_eq!(curve.index(&point), index, "{label}: index of {point:?}");
            if let Some(previous) = &previous
                && manhattan(previous, &point) != 1
            {
                jumps += 1;
                assert_ne!(steps, Continuous, "{label}: jump at {index}");
                assert_ne!(steps, Cyclic, "{label}: jump at {index}");
            }
            previous = Some(point);
        }
        if steps == Jumps {
            assert!(jumps > 0, "{label}: claims jumps but is continuous");
        }
        let closed = manhattan(&previous.expect("nonempty curve"), &curve.point(0)) == 1;
        assert_eq!(steps == Cyclic, closed, "{label}: closing step");
    }

    #[test]
    fn every_registered_curve_has_claims() {
        let claimed: Vec<_> = CLAIMS.iter().map(|(key, _)| *key).collect();
        assert_eq!(claimed, registry::curve_names(true));
    }

    #[test]
    fn curves_are_bijections_with_their_claimed_steps() {
        for (key, grids) in CLAIMS {
            for &(dimension, side, steps) in *grids {
                let label = format!("{key} {dimension}D side {side}");
                let curve = curve_from_name(key, dimension, side).expect(&label);
                check(curve.as_ref(), side, steps, &label);
            }
        }
    }

    #[test]
    fn single_cell_grids_hold_one_point() {
        for key in registry::curve_names(true) {
            let dimension = if matches!(key, "hcurve" | "moore") {
                2
            } else {
                1
            };
            let curve = curve_from_name(key, dimension, 1).expect(key);
            assert_eq!(curve.length(), 1, "{key}");
            assert_eq!(curve.index(&curve.point(0)), 0, "{key}");
        }
    }

    #[test]
    fn onion_3d_outer_faces_follow_plane_order() -> error::Result<()> {
        let face = OnionCurve::<DefaultCoord, DefaultIndex>::new(2, 5)?;
        let cube = OnionCurve::<DefaultCoord, DefaultIndex>::new(3, 5)?;

        for idx in 0..25u64 {
            let p3 = cube.point(idx);
            assert_eq!(p3[0], 0, "Index {} should be on the x=0 face", idx);

            let p2 = face.point(idx);
            assert_eq!(p2[0], p3[1]);
            assert_eq!(p2[1], p3[2]);

            let reconstructed = Point::new(vec![0, p2[0], p2[1]]);
            assert_eq!(cube.index(&reconstructed), idx);
        }
        Ok(())
    }

    #[test]
    fn onion_3d_initial_edge_sequence_matches_definition() -> error::Result<()> {
        let cube = OnionCurve::<DefaultCoord, DefaultIndex>::new(3, 5)?;

        // First two faces occupy indices [0, 50).
        assert_eq!(cube.point(0).as_slice(), &[0, 0, 0]);
        assert_eq!(cube.point(25).as_slice(), &[4, 0, 0]);

        // Following three indices should cover the S3(t) line along x with
        // y=z=0.
        assert_eq!(cube.point(50).as_slice(), &[1, 0, 0]);
        assert_eq!(cube.point(51).as_slice(), &[2, 0, 0]);
        assert_eq!(cube.point(52).as_slice(), &[3, 0, 0]);

        // Confirm index lookups for the same coordinates.
        for (expected, coords) in [(50u64, [1, 0, 0]), (51, [2, 0, 0]), (52, [3, 0, 0])] {
            let pt = Point::new(coords.to_vec());
            assert_eq!(cube.index(&pt), expected);
        }

        Ok(())
    }
}
