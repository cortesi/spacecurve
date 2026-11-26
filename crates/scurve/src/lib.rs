//! CLI utilities for visualizing space-filling curves.
//!
//! This crate exposes helpers used by the `scurve` binary as a tiny library so
//! they can be reused from other binaries (for example, the GUI).

/// Center-out 3D research lab, sparse data visualizations, and measurements.
pub mod accretion;
/// Offline interactive atlas and reproducible measurements for Loom.
pub mod atlas;
/// Commands for generating images from inputs and patterns.
pub mod cmd;
/// Helpers to render maps and drawing primitives.
pub mod map;
/// Writers for offline HTML reports and their companion files.
mod report;

// Re-export command functionality for potential library use.
pub use cmd::*;
