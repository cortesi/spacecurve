//! Property-based tests verifying the bijection property of space-filling
//! curves.
//!
//! All curves must satisfy: curve.index(curve.point(i)) == i for any valid
//! index i.

#![allow(missing_docs, clippy::tests_outside_test_module)]

use proptest::prelude::*;
use spacecurve::{DefaultIndex, curve_from_name, registry};

/// Generate test configurations: (curve_name, dimension, size).
/// We use smaller sizes to keep tests fast while still testing the bijection
/// property.
fn curve_configs() -> Vec<(&'static str, u32, u32)> {
    vec![
        ("peano", 2, 27),
        ("peano", 3, 9),
        ("peano", 6, 3),
        ("coil", 2, 27),
        ("coil", 3, 9),
        ("coil", 6, 3),
        ("half-coil", 2, 27),
        ("half-coil", 3, 9),
        ("half-coil", 6, 3),
        ("harmonious-hilbert", 2, 16),
        ("harmonious-hilbert", 3, 8),
        ("harmonious-hilbert", 6, 2),
        ("moore", 2, 16),
        ("moore", 3, 8),
        ("moore", 6, 2),
        ("loom", 2, 27),
        ("loom", 3, 9),
        ("loom", 6, 3),
        ("meurthe", 2, 27),
        ("meurthe", 3, 9),
        ("meurthe", 6, 3),
        // Hilbert (power-of-two, order*dim < 32)
        ("hilbert", 2, 4),
        ("hilbert", 2, 8),
        ("hilbert", 2, 16),
        ("hilbert", 3, 4),
        ("hilbert", 4, 2),
        // Scan (any size)
        ("scan", 2, 5),
        ("scan", 2, 10),
        ("scan", 3, 4),
        // Z-order (power-of-two)
        ("zorder", 2, 4),
        ("zorder", 2, 8),
        ("zorder", 3, 4),
        // H-curve (power-of-two, dim >= 2)
        ("hcurve", 2, 4),
        ("hcurve", 2, 8),
        ("hcurve", 4, 2),
        // Onion (any size)
        ("onion", 2, 5),
        ("onion", 2, 8),
        ("onion", 3, 4),
        // Hairy Onion (any size)
        ("hairyonion", 2, 5),
        ("hairyonion", 2, 8),
        ("hairyonion", 3, 4),
        // Gray (power-of-two)
        ("gray", 2, 4),
        ("gray", 2, 8),
        ("gray", 3, 4),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(500))]

    /// Test bijection property for Hilbert 2D curves.
    #[test]
    fn bijection_hilbert_2d(index in 0u64..256) {
        let curve = curve_from_name("hilbert", 2, 16).expect("hilbert 2d 16");
        if index < curve.length() {
            let point = curve.point(index);
            let recovered = curve.index(&point);
            prop_assert_eq!(recovered, index, "Hilbert 2D bijection failed");
        }
    }

    /// Test bijection property for Hilbert 3D curves.
    #[test]
    fn bijection_hilbert_3d(index in 0u64..64) {
        let curve = curve_from_name("hilbert", 3, 4).expect("hilbert 3d 4");
        if index < curve.length() {
            let point = curve.point(index);
            let recovered = curve.index(&point);
            prop_assert_eq!(recovered, index, "Hilbert 3D bijection failed");
        }
    }

    /// Test bijection property for Scan curves.
    #[test]
    fn bijection_scan(index in 0u64..100) {
        let curve = curve_from_name("scan", 2, 10).expect("scan 2d 10");
        if index < curve.length() {
            let point = curve.point(index);
            let recovered = curve.index(&point);
            prop_assert_eq!(recovered, index, "Scan bijection failed");
        }
    }

    /// Test bijection property for Z-order curves.
    #[test]
    fn bijection_zorder(index in 0u64..256) {
        let curve = curve_from_name("zorder", 2, 16).expect("zorder 2d 16");
        if index < curve.length() {
            let point = curve.point(index);
            let recovered = curve.index(&point);
            prop_assert_eq!(recovered, index, "Z-order bijection failed");
        }
    }

    /// Test bijection property for H-curve.
    #[test]
    fn bijection_hcurve(index in 0u64..64) {
        let curve = curve_from_name("hcurve", 2, 8).expect("hcurve 2d 8");
        if index < curve.length() {
            let point = curve.point(index);
            let recovered = curve.index(&point);
            prop_assert_eq!(recovered, index, "H-curve bijection failed");
        }
    }

    /// Test bijection property for Onion curves.
    #[test]
    fn bijection_onion(index in 0u64..64) {
        let curve = curve_from_name("onion", 2, 8).expect("onion 2d 8");
        if index < curve.length() {
            let point = curve.point(index);
            let recovered = curve.index(&point);
            prop_assert_eq!(recovered, index, "Onion bijection failed");
        }
    }

    /// Test bijection property for Hairy Onion curves.
    #[test]
    fn bijection_hairyonion(index in 0u64..64) {
        let curve = curve_from_name("hairyonion", 2, 8).expect("hairyonion 2d 8");
        if index < curve.length() {
            let point = curve.point(index);
            let recovered = curve.index(&point);
            prop_assert_eq!(recovered, index, "Hairy Onion bijection failed");
        }
    }

    /// Test bijection property for Gray code curves.
    #[test]
    fn bijection_gray(index in 0u64..256) {
        let curve = curve_from_name("gray", 2, 16).expect("gray 2d 16");
        if index < curve.length() {
            let point = curve.point(index);
            let recovered = curve.index(&point);
            prop_assert_eq!(recovered, index, "Gray bijection failed");
        }
    }
}

// ============================================================================
// Edge case tests (non-property-based)
// ============================================================================

/// Test bijection at index 0 for all curves.
#[test]
fn bijection_at_zero() {
    for (name, dim, size) in curve_configs() {
        let curve = curve_from_name(name, dim, size).expect("curve");
        let point = curve.point(0);
        let recovered = curve.index(&point);
        assert_eq!(
            recovered, 0,
            "{} (dim={}, size={}) failed at index 0",
            name, dim, size
        );
    }
}

/// Test bijection at the last valid index (length - 1) for all curves.
#[test]
fn bijection_at_last_index() {
    for (name, dim, size) in curve_configs() {
        let curve = curve_from_name(name, dim, size).expect("curve");
        let last = curve.length() - 1;
        let point = curve.point(last);
        let recovered = curve.index(&point);
        assert_eq!(
            recovered, last,
            "{} (dim={}, size={}) failed at last index {}",
            name, dim, size, last
        );
    }
}

/// Test bijection at midpoint for all curves.
#[test]
fn bijection_at_midpoint() {
    for (name, dim, size) in curve_configs() {
        let curve = curve_from_name(name, dim, size).expect("curve");
        let mid = curve.length() / 2;
        let point = curve.point(mid);
        let recovered = curve.index(&point);
        assert_eq!(
            recovered, mid,
            "{} (dim={}, size={}) failed at midpoint {}",
            name, dim, size, mid
        );
    }
}

/// Exhaustive bijection test for small curves (validates every index).
#[test]
fn exhaustive_bijection_small_curves() {
    let small_configs = [
        ("hilbert", 2, 4),
        ("hilbert", 3, 2),
        ("scan", 2, 4),
        ("scan", 3, 3),
        ("zorder", 2, 4),
        ("hcurve", 2, 4),
        ("onion", 2, 4),
        ("hairyonion", 2, 4),
        ("gray", 2, 4),
    ];

    for (name, dim, size) in small_configs {
        let curve = curve_from_name(name, dim, size).expect("curve");
        for i in 0..curve.length() {
            let point = curve.point(i);
            let recovered = curve.index(&point);
            assert_eq!(
                recovered, i,
                "{} (dim={}, size={}) bijection failed at index {}",
                name, dim, size, i
            );
        }
    }
}

/// Verify all registered curve types are testable and satisfy bijection.
#[test]
fn all_registered_curves_satisfy_bijection() {
    // Let the registry choose a valid side for each curve's radix.
    let configs: Vec<(&str, u32, u32)> = registry::curve_names(true)
        .into_iter()
        .map(|name| {
            (
                name,
                2,
                registry::next_valid_size::<u32, DefaultIndex>(name, 2, 4).unwrap(),
            )
        })
        .collect();

    for (name, dim, size) in configs {
        let curve = curve_from_name(name, dim, size).unwrap_or_else(|e| {
            panic!(
                "Failed to create {} (dim={}, size={}): {}",
                name, dim, size, e
            )
        });

        // Test at least first, middle, and last indices
        let indices = [0, curve.length() / 2, curve.length() - 1];
        for &i in &indices {
            let point = curve.point(i);
            let recovered = curve.index(&point);
            assert_eq!(
                recovered, i,
                "Curve {} (dim={}, size={}) bijection failed at index {}",
                name, dim, size, i
            );
        }
    }
}
