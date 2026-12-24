//! Dropped items (`ItemEntity`).

use crate::protocol::NbtCompound;

nbt_fields! {
    /// A dropped item.
    Item {
        /// The health; damage destroys the item at zero.
        health: i16 = "Health",
        /// Ticks lived; the item despawns at 6,000.
        age: i16 = "Age",
        /// Ticks until it can be picked up.
        pickup_delay: i16 = "PickupDelay",
        /// The only player who may pick it up.
        owner: [i32; 4] = "Owner",
        /// The entity that dropped it.
        thrower: [i32; 4] = "Thrower",
        // ponytail: an item stack is its raw compound. Upgrade path: the item
        // stack type of milestone 0.2.2.
        /// The stack.
        stack: NbtCompound = "Item",
    }
}
