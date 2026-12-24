//! Falling blocks.

use crate::protocol::{Nbt, NbtCompound};

nbt_fields! {
    /// A falling block.
    FallingBlock {
        /// The block state: a bare block name, or `{id, properties}`.
        block_state: Nbt = "BlockState",
        /// Ticks fallen.
        time: i32 = "Time",
        /// Whether it drops as an item when it cannot be placed.
        drop_item: bool = "DropItem",
        /// Whether it damages what it lands on.
        hurt_entities: bool = "HurtEntities",
        /// Damage per block fallen.
        fall_hurt_amount: f32 = "FallHurtAmount",
        /// The most damage.
        fall_hurt_max: i32 = "FallHurtMax",
        /// The block entity data of the block.
        block_entity: NbtCompound = "TileEntityData",
        /// Whether it is dropped instead of placed on landing.
        cancel_drop: bool = "CancelDrop",
    }
}
