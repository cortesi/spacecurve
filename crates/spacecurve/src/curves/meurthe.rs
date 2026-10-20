//! Meurthe's ternary Peano-family curve in any dimension.
//!
//! Raw child trits equal to two keep their order at the front.
//! The remaining axes follow in reverse order.
//! The construction follows section 6 of Haverkort's survey,
//! <https://arxiv.org/abs/1711.04473>.

use super::ternary::{self, Rule, Ternary};
use crate::{
    SpaceCurve, error,
    point::Point,
    spec::GridSpec,
    types::{Coord, Index},
};

/// A face-continuous Meurthe curve on a grid with power-of-three side lengths.
///
/// Forward and inverse lookups take `O(dimension * order)` time and
/// `O(dimension)` working memory. They do not enumerate or store the grid.
#[derive(Debug)]
pub struct Meurthe<C: Coord, I: Index> {
    /// Shared validated shape and direct indexing state.
    inner: Ternary<C, I>,
}

/// Validate the shared registry and constructor constraints.
pub(crate) fn grid_spec<C: Coord, I: Index>(
    dimension: u32,
    size: C,
) -> error::Result<GridSpec<C, I>> {
    ternary::grid_spec(dimension, size, "Meurthe")
}

impl<C: Coord, I: Index> Meurthe<C, I> {
    /// Construct a `size^dimension` curve, with `size = 3^order`, including
    /// one.
    pub fn from_dimensions(dimension: u32, size: C) -> error::Result<Self> {
        Ok(Self {
            inner: Ternary::from_dimensions(dimension, size, Rule::Meurthe)?,
        })
    }

    /// Number of ternary subdivision levels.
    pub fn order(&self) -> u32 {
        self.inner.order()
    }

    /// Side length per axis.
    pub fn size(&self) -> C {
        self.inner.size()
    }
}

impl<C: Coord, I: Index> SpaceCurve for Meurthe<C, I> {
    type Coord = C;
    type Index = I;

    fn name(&self) -> &'static str {
        self.inner.name()
    }

    fn info(&self) -> &'static str {
        self.inner.info()
    }

    fn dimensions(&self) -> u32 {
        self.inner.dimensions()
    }

    fn length(&self) -> I {
        self.inner.length()
    }

    fn point(&self, index: I) -> Point<C> {
        self.inner.point(index)
    }

    fn index(&self, point: &Point<C>) -> I {
        self.inner.index(point)
    }
}
