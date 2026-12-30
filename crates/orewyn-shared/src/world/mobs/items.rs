//! What the mind of a mob is told of items and clicks, and what it does about them
//! ([ADR-0735](../../../../../docs/adr/ADR-0735-the-provider-of-mobs-carries-items-and-answers-clicks.md)).

use crate::world::Vec3;
use alloc::string::String;

/// How far a mob is told of loose items that its type wants.
pub const ITEMS_RANGE: f64 = 16.0;
/// The most loose items that one mob is told of.
pub const MOB_ITEMS: usize = 8;
/// The most items that a type wants or answers clicks with, and the most pieces of its gear.
pub const MAX_TYPE_ITEMS: usize = 64;
/// In [`MobType::clicks`](super::MobType::clicks), every click: with any item or an empty
/// hand.
pub const ANY_CLICK: &str = "*";
/// The item of a click with an empty main hand.
pub const EMPTY_HAND: &str = "minecraft:air";
/// How far a mob hears a note block, in blocks, as a vanilla allay does.
pub const NOTE_RANGE: u8 = 16;
/// How far a mob hears a jukebox, in blocks, as a vanilla allay does.
pub const JUKEBOX_RANGE: f64 = 10.0;

/// A loose item that a mob could take.
#[derive(Debug, Clone, PartialEq)]
pub struct MobItem {
    /// The ID of its entity, which [`MobAction::take`](super::MobAction::take) names.
    pub id: u128,
    /// Where it lies.
    pub feet: Vec3,
    /// The item, as `namespace:name`.
    pub item: String,
    /// How many.
    pub count: u8,
}

/// What a mob holds in its main hand.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MobStack {
    /// The item, as `namespace:name`.
    pub item: String,
    /// How many.
    pub count: u8,
}

/// A player clicked the mob with an item, or an empty hand, that its type answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MobClick {
    /// The ID of the player.
    pub player: u128,
    /// The item in the hand, as `namespace:name`: [`EMPTY_HAND`] for an empty one.
    pub item: String,
}

/// What a click does to the item. A click that the mind does not answer does nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClickAnswer {
    /// One of the item is used up. Creative mode keeps it.
    Use,
    /// One of the item becomes one of this item, as a bucket becomes a bucket of milk.
    /// Creative mode keeps the item and gets one of this item if they have none.
    Become(String),
    /// One of the item goes into the empty main hand of the mob, which keeps it. Creative
    /// mode keeps the item too. Nothing for a mob that holds something.
    Give,
    /// The player gets what the mob holds in its main hand.
    Take,
}

/// A slot of the gear of a mob.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GearSlot {
    /// The held item.
    MainHand,
    /// The item in the other hand.
    OffHand,
    /// Boots.
    Feet,
    /// Leggings.
    Legs,
    /// A chestplate.
    Chest,
    /// A helmet or whatever else is on the head.
    Head,
    /// What covers the body of an animal, and the block of a sulfur cube.
    Body,
    /// The saddle, and the antenna of a copper golem.
    Saddle,
}

/// A piece that a new mob of a type can have. The first piece of a slot that the dice give
/// is the one that the mob wears.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpawnGear {
    /// Where the mob has it.
    pub slot: GearSlot,
    /// The item, as `namespace:name`.
    pub item: String,
    /// One new mob in this many has it. 1 gives it to all.
    pub one_in: u32,
}
