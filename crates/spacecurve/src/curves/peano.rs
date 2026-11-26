//! Peano's ternary Peano-family curve in any dimension.
//!
//! The child axis order stays the same at each subdivision.
//! The construction follows section 6 of Haverkort's survey,
//! <https://arxiv.org/abs/1711.04473>.

use super::ternary::{Rule, ternary_curve};
use crate::types::{Coord, Index};

ternary_curve!(
    /// A face-continuous Peano curve on a grid with power-of-three side
    /// lengths.
    Peano,
    Rule::Peano
);
