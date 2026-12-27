//! A block that falls as an entity: what a provider says about its flight and landing.

use super::Pos;
use crate::world::prelude::*;

/// A falling block after its move of one tick.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fall {
    /// The block that the entity is in.
    pub pos: Pos,
    /// The height of the block that it was in before the move, at or above `pos`.
    pub from_y: i32,
    /// The state that falls.
    pub state: u32,
    /// Whether the move ended on a block.
    pub on_ground: bool,
    /// How far it has fallen, in blocks.
    pub distance: f64,
}

/// What a falling block does after its move.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Landing {
    /// It keeps falling.
    Fly,
    /// It ends as blocks, set in this order. Each updates its neighbours.
    Place(Vec<(Pos, u32)>),
    /// It ends without a block.
    ///
    /// `ponytail:` vanilla drops the block as an item. Upgrade path: the item entities of 0.3.0.
    Break,
    /// It breaks into its drops where it lands, with this level event: a stalactite or an
    /// icicle.
    Shatter(i32),
}
