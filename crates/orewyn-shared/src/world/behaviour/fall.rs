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
    /// It cannot land: it ends and drops the block of `state` as an item, with the level event.
    /// A world whose entities drop nothing gets neither, as in vanilla.
    Break {
        /// Whose item drops.
        state: u32,
        /// The level event.
        event: Option<i32>,
    },
    /// It is used up, with the level event: a worn out anvil or a suspicious block. Nothing
    /// drops.
    Destroy {
        /// The level event.
        event: Option<i32>,
    },
}
