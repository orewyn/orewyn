//! Item components that come from outside the instance.

use crate::protocol::NbtCompound;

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
