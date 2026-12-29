//! What the kernel reads of the stored NBT of an entity.

use crate::wire::{Nbt, NbtCompound, encode_to_vec};

/// The int that the entity NBT `nbt` holds under `key`.
#[must_use]
pub fn stored_int(nbt: &[u8], key: &str) -> Option<i32> {
    match NbtCompound::decode_stored(&mut &*nbt).ok()?.get(key) {
        Some(Nbt::Int(value)) => Some(*value),
        _ => None,
    }
}

/// Whether the entity NBT `nbt` sets the flag `key`.
#[must_use]
pub fn has_flag(nbt: &[u8], key: &str) -> bool {
    let entity = NbtCompound::decode_stored(&mut &*nbt);
    !nbt.is_empty() && entity.is_ok_and(|e| e.get(key) == Some(&Nbt::Byte(1)))
}

/// The stored NBT of an entity that sets nothing but the flag `key`.
#[must_use]
pub fn flag_nbt(key: &str) -> Vec<u8> {
    encode_to_vec(&NbtCompound::new().with(key, Nbt::Byte(1)))
}
