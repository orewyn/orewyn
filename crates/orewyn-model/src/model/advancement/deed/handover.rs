//! Which way an item passed between a player and an entity.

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
