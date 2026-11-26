//! Half-coil's ternary Peano-family curve in any dimension.
//!
//! The child axis order reverses at even zero-based child ranks.
//! The construction follows section 6 of Haverkort's survey,
//! <https://arxiv.org/abs/1711.04473>.

use super::ternary::{Rule, ternary_curve};
use crate::types::{Coord, Index};

ternary_curve!(
    /// A face-continuous Half-coil curve on a grid with power-of-three side
    /// lengths.
    HalfCoil,
    Rule::HalfCoil
);
