//! A player using an item, or clicking a block, in a way that changes blocks or fluids.

use super::{Pos, Side};
use crate::world::prelude::*;
use crate::world::ticks::Reaction;

/// A use of the held item.
#[derive(Debug, Clone, Copy)]
pub struct ItemUse<'a> {
    /// The item, such as `minecraft:water_bucket`.
    pub item: &'a str,
    /// The clicked block, the clicked side and where on it; `None` for a use in the air. A
    /// client that clicks a block with an item that does nothing to it uses it in the air next.
    pub clicked: Option<(Pos, Side, [f32; 3])>,
    /// Where the player's eyes are.
    pub eyes: [f64; 3],
    /// Where the player looks, in degrees.
    pub yaw: f32,
    /// Degrees up (negative) or down (positive).
    pub pitch: f32,
    /// How far the player reaches a block, in blocks.
    pub reach: f64,
}

/// An item that a dispenser gives out.
#[derive(Debug, Clone, Copy)]
pub struct Dispensed<'a> {
    /// The item, such as `minecraft:water_bucket`.
    pub item: &'a str,
    /// Where the dispenser is.
    pub from: Pos,
    /// Which way it faces.
    pub facing: Side,
}

/// A click on a block with whatever the player holds, such as on a door.
#[derive(Debug, Clone, Copy)]
pub struct BlockUse<'a> {
    /// The clicked block.
    pub pos: Pos,
    /// The clicked side.
    pub face: Side,
    /// Where on the block, from its lowest corner.
    pub cursor: [f32; 3],
    /// The held item; `None` for an empty hand.
    pub item: Option<&'a str>,
    /// Where the player's eyes are.
    pub eyes: [f64; 3],
    /// Where the player looks, in degrees.
    pub yaw: f32,
    /// Degrees up (negative) or down (positive).
    pub pitch: f32,
}

/// What a use of an item, or a click on a block, does.
#[derive(Debug, Clone, PartialEq)]
pub enum Used {
    /// The provider does nothing with this use; the next one is asked.
    NotMine,
    /// The item does something, but not here.
    Refused,
    /// The item was used.
    Done {
        /// What happens to the world.
        reaction: Reaction,
        /// What happens to the item, in survival mode.
        held: Held,
    },
}

/// What becomes of the held item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Held {
    /// Nothing.
    Keep,
    /// One is used up, such as bone meal.
    UseOne,
    /// One turns into another item, such as a bucket into `minecraft:water_bucket`.
    Becomes(String),
    /// A tool loses durability.
    Damage(u32),
}
