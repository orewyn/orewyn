//! Who did a deed, and how a block was used.

use super::{DeedBlock, DeedItem, DeedVehicle, Whereabouts};

/// The player who did something.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Doer {
    /// Where the player is.
    pub at: Whereabouts,
    /// The stacks in the main hand, off hand, head, chest, legs and feet.
    pub equipment: [Option<DeedItem>; 6],
    /// The block that the player stands on, `None` in the air.
    pub stepping_on: Option<(DeedBlock, Whereabouts)>,
    /// What the player sits on, `None` on their own feet.
    pub vehicle: Option<DeedVehicle>,
}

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
