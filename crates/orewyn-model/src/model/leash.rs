//! Leashes, as clients are told of them.

use uuid::Uuid;

/// Who holds a leash.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum LeashHolder {
    /// A player, by UUID.
    Player(Uuid),
    /// A knot on a fence, a mob or a boat.
    Entity(u64),
}
