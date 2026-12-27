//! The body of the block events.

use orewyn_shared::world::ticks::Cause;

use crate::kernel::store::EntityId;

/// What a block event carries (`orewyn:block/flow`, `spread`, `grow` and `explode`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockChange {
    /// The block that causes the change.
    pub from: [i32; 3],
    /// The states to set, all or none; the event names the first.
    pub blocks: Vec<([i32; 3], u32)>,
    /// The state at the first position when the change was raised.
    pub was: u32,
    /// Why the blocks change.
    pub cause: Cause,
    /// The player whose explosion it is.
    pub owner: Option<EntityId>,
}
