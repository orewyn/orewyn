//! What the mind of a mob is told of items and clicks, and what it does about them
//! ([ADR-0735](../../../../../docs/adr/ADR-0735-the-provider-of-mobs-carries-items-and-answers-clicks.md)).

use alloc::string::String;

/// How far a mob is told of loose items that its type wants.
pub const ITEMS_RANGE: f64 = 16.0;
/// The most loose items that one mob is told of.
pub const MOB_ITEMS: usize = 8;
/// The most items that a type wants or answers clicks with, and the most pieces of its gear.
pub const MAX_TYPE_ITEMS: usize = 64;

/// A loose item that a mob could take.
#[derive(Debug, Clone, PartialEq)]
pub struct MobItem {
    /// The ID of its entity, which [`MobAction::take`](super::MobAction::take) names.
    pub id: u128,
    /// Where it lies.
    pub feet: [f64; 3],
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

/// A player clicked the mob with an item that its type answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MobClick {
    /// The ID of the player.
    pub player: u128,
    /// The item in the hand, as `namespace:name`.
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
}

/// A slot of the gear that a mob spawns with.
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
