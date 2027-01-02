//! How a block was used, and which way an item passed.

/// How a block was used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum BlockDeed {
    /// The player placed it.
    Placed,
    /// The player used an item on it.
    ItemUsedOn,
    /// The player used it, with an item or without.
    Used,
    /// The player used it, not using the item.
    UsedWithoutItem,
    /// An allay of the player dropped an item at it.
    AllayDroppedOn,
}

/// What an item passed between a player and an entity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Handover {
    /// The player used the item on the entity.
    Used,
    /// The entity picked up the item that the player threw.
    ToEntity,
    /// The player picked up the item that the entity threw.
    ToPlayer,
}
