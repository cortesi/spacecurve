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

/// Box a newly constructed curve for a registry entry.
fn boxed<C: Coord, I: Index>(
    curve: error::Result<impl SpaceCurve<Coord = C, Index = I> + 'static>,
) -> error::Result<Box<dyn SpaceCurve<Coord = C, Index = I>>> {
    Ok(Box::new(curve?))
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
            build_spec: GridSpec::power_of_two_indexed,
            ctor: |spec| {
                boxed(hilbert::Hilbert::from_dimensions(
                    spec.dimension(),
                    spec.size(),
                ))
            },
        },
        CurveEntry {
            key: "scan",
            size_base: None,
            display: "Scan",
            constraints: "any size>=1; any dimension>=1".to_string(),
            experimental: false,
            build_spec: GridSpec::new,
            ctor: |spec| boxed(scan::Scan::from_dimensions(spec.dimension(), spec.size())),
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
            build_spec: GridSpec::power_of_two_indexed,
            ctor: |spec| {
                boxed(zorder::ZOrder::from_dimensions(
                    spec.dimension(),
                    spec.size(),
                ))
            },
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
            build_spec: hcurve::grid_spec,
            ctor: |spec| {
                boxed(hcurve::HCurve::from_dimensions(
                    spec.dimension(),
                    spec.size(),
                ))
            },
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
            build_spec: GridSpec::new,
            ctor: |spec| boxed(onion::OnionCurve::new(spec.dimension(), spec.size())),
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
            build_spec: GridSpec::new,
            ctor: |spec| {
                boxed(hairyonion::HairyOnionCurve::new(
                    spec.dimension(),
                    spec.size(),
                ))
            },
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
            build_spec: GridSpec::power_of_two_indexed,
            ctor: |spec| boxed(gray::Gray::from_dimensions(spec.dimension(), spec.size())),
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
            ctor: |spec| boxed(loom::Loom::from_dimensions(spec.dimension(), spec.size())),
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
            ctor: |spec| {
                boxed(meurthe::Meurthe::from_dimensions(
                    spec.dimension(),
                    spec.size(),
                ))
            },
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
            ctor: |spec| boxed(peano::Peano::from_dimensions(spec.dimension(), spec.size())),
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
            ctor: |spec| boxed(coil::Coil::from_dimensions(spec.dimension(), spec.size())),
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
            ctor: |spec| {
                boxed(half_coil::HalfCoil::from_dimensions(
                    spec.dimension(),
                    spec.size(),
                ))
            },
        },
        CurveEntry {
            key: "harmonious-hilbert",
            display: "Harmonious Hilbert",
            constraints: format!(
                "size=2^order; dimension>=1; order*dimension < {index_bits} (index bits)"
            ),
            size_base: Some(2),
            experimental: false,
            build_spec: GridSpec::power_of_two_indexed,
            ctor: |spec| {
                boxed(harmonious::HarmoniousHilbert::from_dimensions(
                    spec.dimension(),
                    spec.size(),
                ))
            },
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
            ctor: |spec| boxed(moore::Moore::from_dimensions(spec.dimension(), spec.size())),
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
