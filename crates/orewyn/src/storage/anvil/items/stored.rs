//! A block entity that comes from outside, such as from a plugin or a command.

use crate::wire::{Encode, Nbt, NbtCompound};

/// The stored form of `nbt`, without its position keys.
pub(super) fn check(nbt: &[u8]) -> Result<Vec<u8>, String> {
    let mut input = nbt;
    let mut c =
        NbtCompound::decode_stored(&mut input).map_err(|e| format!("a block entity's NBT: {e}"))?;
    if !input.is_empty() {
        return Err("bytes follow a block entity's NBT".to_owned());
    }
    if !matches!(c.get("id"), Some(Nbt::String(_))) {
        return Err("a block entity names no type in `id`".to_owned());
    }
    for key in ["x", "y", "z"] {
        c.remove(key);
    }
    let mut out = Vec::new();
    c.encode(&mut out);
    Ok(out)
}
