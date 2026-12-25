//! Item components that come from outside the instance.

use crate::wire::NbtCompound;

/// Empty, or one network NBT compound.
pub(super) fn check(bytes: &[u8]) -> Result<(), String> {
    if bytes.is_empty() {
        return Ok(());
    }
    let mut input = bytes;
    NbtCompound::decode_stored(&mut input).map_err(|e| format!("an item's components: {e}"))?;
    if input.is_empty() {
        Ok(())
    } else {
        Err("bytes follow an item's components".to_owned())
    }
}

pub(crate) fn decode(nbt: &[u8]) -> NbtCompound {
    let mut input = nbt;
    if input.is_empty() {
        return NbtCompound::new();
    }
    NbtCompound::decode_stored(&mut input).unwrap_or_else(|e| {
        tracing::error!(exception.message = %e, "bad block entity");
        NbtCompound::new()
    })
}
