//! Item frames, plain and glowing.

use crate::protocol::NbtCompound;

nbt_fields! {
    /// An item frame.
    ItemFrame {
        /// The block the frame occupies.
        block_pos: [i32; 3] = "block_pos",
        /// The side it faces, 0 (down) to 5 (east).
        facing: i8 = "Facing",
        /// The stack in the frame.
        item: NbtCompound = "Item",
        /// The rotation of the item, 0 to 7.
        item_rotation: i8 = "ItemRotation",
        /// The chance that breaking it drops the item.
        item_drop_chance: f32 = "ItemDropChance",
        /// Whether the frame is invisible.
        invisible: bool = "Invisible",
        /// Whether it cannot be moved or changed.
        fixed: bool = "Fixed",
    }
}
