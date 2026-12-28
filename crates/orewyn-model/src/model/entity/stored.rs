//! Flags of the stored NBT of an entity.

use crate::wire::{Nbt, NbtCompound};

/// Whether the stored NBT of an entity sets the flag `key`, such as `NoGravity` or `NoAI`.
#[must_use]
pub fn stored_flag(mut nbt: &[u8], key: &str) -> bool {
    NbtCompound::decode_stored(&mut nbt)
        .is_ok_and(|c| matches!(c.get(key), Some(Nbt::Byte(v)) if *v != 0))
}
