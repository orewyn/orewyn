//! Deleting the stored light, so that it is computed again.

use crate::protocol::NbtCompound;

use crate::storage::upgrade::fixer::FixError;
use crate::storage::upgrade::nbt::each;

/// Removes the light arrays of every chunk section.
pub(super) fn remove_arrays(chunk: &mut NbtCompound) -> Result<(), FixError> {
    each(chunk, "sections", |s| {
        s.remove("BlockLight");
        s.remove("SkyLight");
        Ok(())
    })
}

/// Removes all light and the flag that says it is there.
pub(super) fn delete(chunk: &mut NbtCompound) -> Result<(), FixError> {
    chunk.remove("isLightOn");
    remove_arrays(chunk)
}
