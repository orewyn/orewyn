//! Placing blocks with an item.

use super::{Pos, Side};
use crate::world::prelude::*;

/// A player using an item that places blocks.
#[derive(Debug, Clone, Copy)]
pub struct Placement<'a> {
    /// The item, such as `minecraft:torch`.
    pub item: &'a str,
    /// The block that was clicked.
    pub against: Pos,
    /// The clicked side.
    pub face: Side,
    /// Where on the clicked block, from its lowest corner.
    pub cursor: [f32; 3],
    /// Where the player looks, in degrees.
    pub yaw: f32,
    /// Degrees up (negative) or down (positive).
    pub pitch: f32,
    /// The player sneaks, which keeps a chest from joining a chest beside it.
    pub sneaking: bool,
}

/// What an item does when it is used on a block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Placed {
    /// The provider does not know the item. The next one is asked.
    NotMine,
    /// The item places blocks, but not here.
    Refused,
    /// The states to set, the block that the player placed first.
    Blocks(Vec<(Pos, u32)>),
}
