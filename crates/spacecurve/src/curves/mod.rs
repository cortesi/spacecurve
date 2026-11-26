//! Modules implementing individual curve families.

/// Accretion: center-out 3D research curves with continuous Hilbert refinement.
pub mod accretion;
/// Coil: ternary Peano-family curve with reversed child axis orders.
pub mod coil;
/// Gray-code based traversal over a hyper-rectangular grid.
pub mod gray;
/// Hairy Onion: tiled 2D onion spirals connected in higher dimensions.
pub mod hairyonion;
/// Half-coil: ternary Peano-family curve with alternating child axis orders.
pub mod half_coil;
/// Harmonious Hilbert: compatible traversals of origin-anchored faces.
pub mod harmonious;
/// H-curve: a cyclic Hilbert-like curve over subcubes in Gray-code order.
pub mod hcurve;
/// Classic Hilbert curves and utilities.
pub mod hilbert;
/// Internal 2D Hilbert helpers.
mod hilbert2;
/// Shared helpers for Hilbert variants.
mod hilbert_common;
/// Internal N-D Hilbert helpers.
mod hilbertn;
/// Loom: ternary recursion with address-sensitive, balanced axis roles.
pub mod loom;
/// Meurthe: ternary Peano-family curve with child-dependent axis permutations.
pub mod meurthe;
/// Moore: closed N-dimensional traversal built from reflected Hilbert cells.
pub mod moore;
/// Onion curve family operating on L∞ shells (single consolidated module).
pub mod onion;
/// Peano: ternary recursion with a fixed child axis order.
pub mod peano;
/// Simple serpentine scan (boustrophedon) traversal.
pub mod scan;
/// Shared indexing for the published ternary Peano families.
mod ternary;
/// Z-order (Morton) bit-interleaving.
pub mod zorder;
