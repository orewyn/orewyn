//! A player using an item, or clicking a block, in a way that changes blocks or fluids.

use super::{Pos, Side};
use crate::world::prelude::*;
use crate::world::ticks::Reaction;

/// A use of the held item.
#[derive(Debug, Clone, Copy)]
pub struct ItemUse<'a> {
    /// The item, such as `minecraft:water_bucket`.
    pub item: &'a str,
    /// The clicked block, the clicked side and where on it. `None` is for a use in the air. A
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
    /// Whether a shield in the other hand waits for this use, so that a tool leaves the block as it
    /// is. This is true when the player holds one and does not sneak.
    pub shielded: bool,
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
    /// The components of the item, as network NBT.
    pub components: &'a [u8],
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
    /// The held item. `None` is for an empty hand.
    pub item: Option<&'a str>,
    /// Where the player's eyes are.
    pub eyes: [f64; 3],
    /// Where the player looks, in degrees.
    pub yaw: f32,
    /// Degrees up (negative) or down (positive).
    pub pitch: f32,
    /// What the components of the held item say.
    pub facts: ItemFacts,
}

/// The components of an item that a block cares about. A provider does not read item data.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ItemFacts {
    /// A potion of water.
    pub water_potion: bool,
    /// It has a dye colour, `minecraft:dyed_color`.
    pub dyed: bool,
    /// It has a banner pattern, `minecraft:banner_patterns`.
    pub patterned: bool,
    /// The chance in percent that a composter gains a layer from it. The chance is 0 for none.
    pub compost: u8,
}

/// A change of the components of one held item, which keeps the rest of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ItemEdit {
    /// Loses its dye colour. Vanilla does so in creative mode too.
    Undye,
    /// Loses the top pattern of a banner.
    PopPattern,
    /// Turns into another item, such as a dyed shulker box into a plain one.
    Transmute(String),
    /// Turns into a bottle of water.
    WaterBottle,
    /// A compass points at the lodestone in this world, or at nothing any more.
    Lodestone(Option<(String, Pos)>),
    /// A debug stick remembers which property of a block it changes.
    DebugProperty {
        /// The name of the block.
        block: String,
        /// The name of the property.
        property: String,
    },
}

/// What a use of an item, or a click on a block, does.
#[derive(Debug, Clone, PartialEq)]
#[allow(
    clippy::large_enum_variant,
    reason = "made once for a click and matched at once; a box would cost an allocation"
)]
pub enum Used {
    /// The provider does nothing with this use. The next one is asked.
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
    /// The components of one change.
    Edited(ItemEdit),
}

/// What a claimed block does to a dispenser's item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DispenseAnswer {
    /// The plugin used the item, at this cost.
    Used(Held),
    /// The dispense fails: the dispenser keeps the item and does not throw it out.
    Refused,
}
