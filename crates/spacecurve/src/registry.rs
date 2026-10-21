use crate::{
    curves::{
        coil, gray, hairyonion, half_coil, harmonious, hcurve, hilbert, loom, meurthe, moore,
        onion, peano, scan, zorder,
    },
    error,
    spacecurve::SpaceCurve,
    spec::GridSpec,
    types::{Coord, DefaultCoord, DefaultIndex, Index},
};

/// Boxed curve constructor used by the registry.
type CurveCtor<C, I> =
    fn(&GridSpec<C, I>) -> error::Result<Box<dyn SpaceCurve<Coord = C, Index = I>>>;

/// Metadata and constructor for a curve type.
pub struct CurveEntry<C: Coord, I: Index> {
    /// Canonical, lowercase key (as accepted by CLI/APIs).
    pub key: &'static str,
    /// Human-friendly display name.
    pub display: &'static str,
    /// Human-friendly constraints summary suitable for help text.
    pub constraints: String,
    /// Required side-length radix, or `None` when arbitrary side lengths work.
    pub size_base: Option<u32>,
    /// Whether this curve is experimental and should be hidden in stable UIs.
    pub experimental: bool,
    /// Build a validated grid specification for this curve.
    pub build_spec: fn(u32, C) -> error::Result<GridSpec<C, I>>,
    /// Construct the curve given a validated grid specification.
    pub ctor: CurveCtor<C, I>,
}

// --- Per-curve validators
// -----------------------------------------------------

/// Hilbert pre-validation aligned with constructor invariants.
fn v_hilbert<C: Coord, I: Index>(dim: u32, size: C) -> error::Result<GridSpec<C, I>> {
    let spec = GridSpec::<C, I>::power_of_two(dim, size)?;
    spec.require_index_bits_lt(I::BITS)?;
    Ok(spec)
}

/// H-curve pre-validation aligned with constructor invariants.
fn v_hcurve<C: Coord, I: Index>(dim: u32, size: C) -> error::Result<GridSpec<C, I>> {
    if dim < 2 {
        return Err(error::Error::Shape("dimension must be >= 2".to_string()));
    }
    if dim >= 32 {
        return Err(error::Error::Shape("dimension must be < 32".to_string()));
    }
    let spec = GridSpec::<C, I>::power_of_two(dim, size)?;
    let total_bits = (spec.order().unwrap() as u128) * (dim as u128);
    if total_bits >= I::BITS as u128 {
        return Err(error::Error::Size(format!(
            "Curve size exceeds index limits (D*O must be < {})",
            I::BITS
        )));
    }
    Ok(spec)
}

/// Z-order (Morton) pre-validation aligned with constructor invariants.
fn v_zorder<C: Coord, I: Index>(dim: u32, size: C) -> error::Result<GridSpec<C, I>> {
    let spec = GridSpec::<C, I>::power_of_two(dim, size)?;
    spec.require_index_bits_lt(I::BITS)?;
    Ok(spec)
}

/// Onion pre-validation: generic shape/length checks.
fn v_onion<C: Coord, I: Index>(dim: u32, size: C) -> error::Result<GridSpec<C, I>> {
    GridSpec::<C, I>::new(dim, size)
}

/// Hairy Onion pre-validation: generic shape/length checks.
fn v_hairyonion<C: Coord, I: Index>(dim: u32, size: C) -> error::Result<GridSpec<C, I>> {
    GridSpec::<C, I>::new(dim, size)
}

/// Scan pre-validation: generic shape/length checks.
fn v_scan<C: Coord, I: Index>(dim: u32, size: C) -> error::Result<GridSpec<C, I>> {
    GridSpec::<C, I>::new(dim, size)
}

/// Gray pre-validation: generic shape/length checks.
fn v_gray<C: Coord, I: Index>(dim: u32, size: C) -> error::Result<GridSpec<C, I>> {
    let spec = GridSpec::<C, I>::power_of_two(dim, size)?;
    spec.require_index_bits_lt(I::BITS)?;
    Ok(spec)
}

// --- Per-curve constructors (boxed trait objects) ----------------------------

/// Construct a boxed Hilbert instance.
fn c_hilbert<C: Coord, I: Index>(
    spec: &GridSpec<C, I>,
) -> error::Result<Box<dyn SpaceCurve<Coord = C, Index = I>>> {
    Ok(Box::new(hilbert::Hilbert::<C, I>::from_dimensions(
        spec.dimension(),
        spec.size(),
    )?))
}

/// Construct a boxed H-curve instance.
fn c_hcurve<C: Coord, I: Index>(
    spec: &GridSpec<C, I>,
) -> error::Result<Box<dyn SpaceCurve<Coord = C, Index = I>>> {
    Ok(Box::new(hcurve::HCurve::<C, I>::from_dimensions(
        spec.dimension(),
        spec.size(),
    )?))
}

/// Construct a boxed Z-order instance.
fn c_zorder<C: Coord, I: Index>(
    spec: &GridSpec<C, I>,
) -> error::Result<Box<dyn SpaceCurve<Coord = C, Index = I>>> {
    Ok(Box::new(zorder::ZOrder::<C, I>::from_dimensions(
        spec.dimension(),
        spec.size(),
    )?))
}

/// Construct a boxed Onion instance.
fn c_onion<C: Coord, I: Index>(
    spec: &GridSpec<C, I>,
) -> error::Result<Box<dyn SpaceCurve<Coord = C, Index = I>>> {
    Ok(Box::new(onion::OnionCurve::<C, I>::new(
        spec.dimension(),
        spec.size(),
    )?))
}

/// Construct a boxed Hairy Onion instance.
fn c_hairyonion<C: Coord, I: Index>(
    spec: &GridSpec<C, I>,
) -> error::Result<Box<dyn SpaceCurve<Coord = C, Index = I>>> {
    Ok(Box::new(hairyonion::HairyOnionCurve::<C, I>::new(
        spec.dimension(),
        spec.size(),
    )?))
}

/// Construct a boxed Scan instance.
fn c_scan<C: Coord, I: Index>(
    spec: &GridSpec<C, I>,
) -> error::Result<Box<dyn SpaceCurve<Coord = C, Index = I>>> {
    Ok(Box::new(scan::Scan::<C, I>::from_dimensions(
        spec.dimension(),
        spec.size(),
    )?))
}

/// Construct a boxed Gray instance.
fn c_gray<C: Coord, I: Index>(
    spec: &GridSpec<C, I>,
) -> error::Result<Box<dyn SpaceCurve<Coord = C, Index = I>>> {
    Ok(Box::new(gray::Gray::<C, I>::from_dimensions(
        spec.dimension(),
        spec.size(),
    )?))
}

/// Construct a boxed Loom instance.
fn c_loom<C: Coord, I: Index>(
    spec: &GridSpec<C, I>,
) -> error::Result<Box<dyn SpaceCurve<Coord = C, Index = I>>> {
    Ok(Box::new(loom::Loom::<C, I>::from_dimensions(
        spec.dimension(),
        spec.size(),
    )?))
}

/// Construct a boxed Meurthe instance.
fn c_meurthe<C: Coord, I: Index>(
    spec: &GridSpec<C, I>,
) -> error::Result<Box<dyn SpaceCurve<Coord = C, Index = I>>> {
    Ok(Box::new(meurthe::Meurthe::<C, I>::from_dimensions(
        spec.dimension(),
        spec.size(),
    )?))
}

/// Construct a boxed Peano instance.
fn c_peano<C: Coord, I: Index>(
    spec: &GridSpec<C, I>,
) -> error::Result<Box<dyn SpaceCurve<Coord = C, Index = I>>> {
    Ok(Box::new(peano::Peano::<C, I>::from_dimensions(
        spec.dimension(),
        spec.size(),
    )?))
}

/// Construct a boxed Coil instance.
fn c_coil<C: Coord, I: Index>(
    spec: &GridSpec<C, I>,
) -> error::Result<Box<dyn SpaceCurve<Coord = C, Index = I>>> {
    Ok(Box::new(coil::Coil::<C, I>::from_dimensions(
        spec.dimension(),
        spec.size(),
    )?))
}

/// Construct a boxed Half-coil instance.
fn c_half_coil<C: Coord, I: Index>(
    spec: &GridSpec<C, I>,
) -> error::Result<Box<dyn SpaceCurve<Coord = C, Index = I>>> {
    Ok(Box::new(half_coil::HalfCoil::<C, I>::from_dimensions(
        spec.dimension(),
        spec.size(),
    )?))
}

/// Construct a boxed Harmonious Hilbert instance.
fn c_harmonious<C: Coord, I: Index>(
    spec: &GridSpec<C, I>,
) -> error::Result<Box<dyn SpaceCurve<Coord = C, Index = I>>> {
    Ok(Box::new(
        harmonious::HarmoniousHilbert::<C, I>::from_dimensions(spec.dimension(), spec.size())?,
    ))
}

/// Construct a boxed Moore instance.
fn c_moore<C: Coord, I: Index>(
    spec: &GridSpec<C, I>,
) -> error::Result<Box<dyn SpaceCurve<Coord = C, Index = I>>> {
    Ok(Box::new(moore::Moore::<C, I>::from_dimensions(
        spec.dimension(),
        spec.size(),
    )?))
}

/// Public list of curve keys accepted by the library and CLI.
pub const CURVE_NAMES: &[&str] = &[
    "hilbert",
    "scan",
    "zorder",
    "hcurve",
    "onion",
    "hairyonion",
    "gray",
    "loom",
    "meurthe",
    "peano",
    "coil",
    "half-coil",
    "harmonious-hilbert",
    "moore",
];

/// Build the registry entries for the requested numeric widths.
fn registry<C: Coord, I: Index>() -> Vec<CurveEntry<C, I>> {
    let index_bits = I::BITS;
    vec![
        CurveEntry {
            key: "hilbert",
            size_base: Some(2),
            display: "Hilbert",
            constraints: format!(
                "size=2^order; order*dimension < {} (index bits)",
                index_bits
            ),
            experimental: false,
            build_spec: v_hilbert::<C, I>,
            ctor: c_hilbert::<C, I>,
        },
        CurveEntry {
            key: "scan",
            size_base: None,
            display: "Scan",
            constraints: "any size>=1; any dimension>=1".to_string(),
            experimental: false,
            build_spec: v_scan::<C, I>,
            ctor: c_scan::<C, I>,
        },
        CurveEntry {
            key: "zorder",
            size_base: Some(2),
            display: "Z-order (Morton)",
            constraints: format!(
                "size=2^bitwidth; bitwidth*dimension < {} (index bits)",
                index_bits
            ),
            experimental: false,
            build_spec: v_zorder::<C, I>,
            ctor: c_zorder::<C, I>,
        },
        CurveEntry {
            key: "hcurve",
            size_base: Some(2),
            display: "H-curve",
            constraints: format!(
                "dimension>=2; dimension<32; size=2^order; order*dimension < {}",
                index_bits
            ),
            experimental: false,
            build_spec: v_hcurve::<C, I>,
            ctor: c_hcurve::<C, I>,
        },
        CurveEntry {
            key: "onion",
            size_base: None,
            display: "Onion",
            constraints: format!(
                "any size>=1; any dimension>=1; length=size^dimension fits {}-bit index",
                index_bits
            ),
            experimental: false,
            build_spec: v_onion::<C, I>,
            ctor: c_onion::<C, I>,
        },
        CurveEntry {
            key: "hairyonion",
            size_base: None,
            display: "Hairy Onion",
            constraints: format!(
                "any size>=1; any dimension>=1; length=size^dimension fits {}-bit index",
                index_bits
            ),
            experimental: true,
            build_spec: v_hairyonion::<C, I>,
            ctor: c_hairyonion::<C, I>,
        },
        CurveEntry {
            key: "gray",
            size_base: Some(2),
            display: "Gray (BRGC)",
            constraints: format!(
                "size=2^bitwidth; bitwidth*dimension < {} (index bits)",
                index_bits
            ),
            experimental: false,
            build_spec: v_gray::<C, I>,
            ctor: c_gray::<C, I>,
        },
        CurveEntry {
            key: "loom",
            display: "Loom",
            constraints: format!(
                "size=3^order; dimension>=1; size^dimension fits {index_bits}-bit index"
            ),
            size_base: Some(3),
            experimental: false,
            build_spec: loom::grid_spec::<C, I>,
            ctor: c_loom::<C, I>,
        },
        CurveEntry {
            key: "meurthe",
            display: "Meurthe",
            constraints: format!(
                "size=3^order; dimension>=1; size^dimension fits {index_bits}-bit index"
            ),
            size_base: Some(3),
            experimental: false,
            build_spec: meurthe::grid_spec::<C, I>,
            ctor: c_meurthe::<C, I>,
        },
        CurveEntry {
            key: "peano",
            display: "Peano",
            constraints: format!(
                "size=3^order; dimension>=1; size^dimension fits {index_bits}-bit index"
            ),
            size_base: Some(3),
            experimental: false,
            build_spec: peano::grid_spec::<C, I>,
            ctor: c_peano::<C, I>,
        },
        CurveEntry {
            key: "coil",
            display: "Coil",
            constraints: format!(
                "size=3^order; dimension>=1; size^dimension fits {index_bits}-bit index"
            ),
            size_base: Some(3),
            experimental: false,
            build_spec: coil::grid_spec::<C, I>,
            ctor: c_coil::<C, I>,
        },
        CurveEntry {
            key: "half-coil",
            display: "Half-coil",
            constraints: format!(
                "size=3^order; dimension>=1; size^dimension fits {index_bits}-bit index"
            ),
            size_base: Some(3),
            experimental: false,
            build_spec: half_coil::grid_spec::<C, I>,
            ctor: c_half_coil::<C, I>,
        },
        CurveEntry {
            key: "harmonious-hilbert",
            display: "Harmonious Hilbert",
            constraints: format!(
                "size=2^order; dimension>=1; order*dimension < {index_bits} (index bits)"
            ),
            size_base: Some(2),
            experimental: false,
            build_spec: harmonious::grid_spec::<C, I>,
            ctor: c_harmonious::<C, I>,
        },
        CurveEntry {
            key: "moore",
            display: "Moore",
            constraints: format!(
                "dimension>=2; size=2^order; order*dimension < {index_bits} (index bits)"
            ),
            size_base: Some(2),
            experimental: false,
            build_spec: moore::grid_spec::<C, I>,
            ctor: c_moore::<C, I>,
        },
    ]
}

/// Return curve keys, optionally filtering out experimental entries.
pub fn curve_names(include_experimental: bool) -> Vec<&'static str> {
    registry::<DefaultCoord, DefaultIndex>()
        .into_iter()
        .filter(|entry| include_experimental || !entry.experimental)
        .map(|entry| entry.key)
        .collect()
}

/// Look up a registry entry by key (case-sensitive).
pub fn find<C: Coord, I: Index>(key: &str) -> Option<CurveEntry<C, I>> {
    registry::<C, I>().into_iter().find(|e| e.key == key)
}

/// Validate a curve specification using the registry without constructing it.
pub fn validate<C: Coord, I: Index>(key: &str, dimension: u32, size: C) -> error::Result<()> {
    match find::<C, I>(key) {
        Some(entry) => {
            (entry.build_spec)(dimension, size)?;
            Ok(())
        }
        None => Err(error::Error::Unknown(format!("unknown pattern: \"{key}\""))),
    }
}

/// Return the smallest supported side length at least as large as `requested`.
///
/// Power-constrained curves round to their own radix. Dimension, coordinate,
/// and index-capacity errors remain errors; no clamping or downsampling occurs.
pub fn next_valid_size<C: Coord, I: Index>(
    key: &str,
    dimension: u32,
    requested: C,
) -> error::Result<C> {
    let entry = find::<C, I>(key)
        .ok_or_else(|| error::Error::Unknown(format!("unknown pattern: \"{key}\"")))?;
    if requested.is_zero() {
        return Err(error::Error::Size("size must be >= 1".to_string()));
    }
    let size = if let Some(base) = entry.size_base {
        let base = C::from(base).expect("radix fits coordinate type");
        let mut size = C::one();
        while size < requested {
            size = size.checked_mul(&base).ok_or_else(|| {
                error::Error::Size("next supported size exceeds coordinate bounds".to_string())
            })?;
        }
        size
    } else {
        requested
    };
    (entry.build_spec)(dimension, size)?;
    Ok(size)
}

/// Construct a curve by key after validating via the registry.
pub fn construct<C: Coord, I: Index>(
    key: &str,
    dimension: u32,
    size: C,
) -> error::Result<Box<dyn SpaceCurve<Coord = C, Index = I> + 'static>> {
    match find::<C, I>(key) {
        Some(entry) => {
            let spec = (entry.build_spec)(dimension, size)?;
            (entry.ctor)(&spec)
        }
        None => Err(error::Error::Unknown(format!("unknown pattern: \"{key}\""))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_registry_consistency() {
        let mut registry_keys: Vec<&str> = registry::<DefaultCoord, DefaultIndex>()
            .iter()
            .map(|e| e.key)
            .collect();
        let mut names_list: Vec<&str> = CURVE_NAMES.to_vec();

        registry_keys.sort();
        names_list.sort();

        assert_eq!(
            registry_keys, names_list,
            "registry keys and CURVE_NAMES must be identical"
        );
    }

    #[test]
    fn size_rounding_respects_each_radix_and_capacity() {
        for key in ["loom", "meurthe", "peano", "coil", "half-coil"] {
            assert!(curve_names(false).contains(&key));
            assert_eq!(next_valid_size::<u32, u64>(key, 2, 10).unwrap(), 27);
            assert_eq!(next_valid_size::<u32, u64>(key, 3, 9).unwrap(), 9);
            assert!(next_valid_size::<u32, u64>(key, 0, 10).is_err());
            assert!(next_valid_size::<u32, u64>(key, 2, 0).is_err());
            assert!(next_valid_size::<u32, u64>(key, 2, u32::MAX).is_err());
            assert!(next_valid_size::<u32, u32>(key, 21, 3).is_err());
        }
        assert_eq!(next_valid_size::<u32, u64>("hilbert", 2, 10).unwrap(), 16);
        assert_eq!(
            next_valid_size::<u32, u64>("harmonious-hilbert", 3, 10).unwrap(),
            16
        );
        assert_eq!(next_valid_size::<u32, u64>("moore", 2, 10).unwrap(), 16);
        assert_eq!(next_valid_size::<u32, u64>("moore", 3, 10).unwrap(), 16);
        assert!(next_valid_size::<u32, u64>("moore", 1, 10).is_err());
        assert_eq!(next_valid_size::<u32, u64>("scan", 2, 10).unwrap(), 10);
        assert!(next_valid_size::<u32, u64>("unknown", 2, 10).is_err());
    }
}
