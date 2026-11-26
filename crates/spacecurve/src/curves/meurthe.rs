//! Meurthe's ternary Peano-family curve in any dimension.
//!
//! Raw child trits equal to two keep their order at the front.
//! The remaining axes follow in reverse order.
//! The construction follows section 6 of Haverkort's survey,
//! <https://arxiv.org/abs/1711.04473>.

use super::ternary::{Rule, ternary_curve};
use crate::types::{Coord, Index};

ternary_curve!(
    /// A face-continuous Meurthe curve on a grid with power-of-three side
    /// lengths.
    Meurthe,
    Rule::Meurthe
);
