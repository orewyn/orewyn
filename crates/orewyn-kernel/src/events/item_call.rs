//! What the events of a player's items carry.

use orewyn_contracts::contracts::Handle;

/// What is about to happen to an item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemActKind {
    /// Leave the player (`orewyn:player/drop-item`).
    Drop,
    /// Go from the ground into the inventory (`orewyn:player/pickup-item`).
    Pickup,
    /// Be eaten or drunk (`orewyn:player/consume-item`).
    Consume,
    /// Lose durability (`orewyn:player/damage-item`).
    Damage {
        /// The durability that it loses.
        damage: u32,
        /// Whether that breaks it.
        breaks: bool,
    },
}

/// What a drop, pickup, consume or damage event carries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemCall {
    /// Whose item it is.
    pub player: Handle,
    /// Its ID, such as `minecraft:bread`.
    pub item: String,
    /// How many items it concerns.
    pub count: u8,
    /// What happens to it.
    pub act: ItemActKind,
    /// The stack that is consumed, packed as `host:inventory` packs one; empty for the others.
    pub stack: Vec<u8>,
    /// Which of the things that the kernel holds back this is.
    pub(crate) ticket: u64,
}
