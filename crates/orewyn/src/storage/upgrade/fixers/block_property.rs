//! Renaming a property of one block, for the steps before 5006 (`Name`, `Properties`).

use crate::protocol::{Nbt, NbtCompound};

use crate::storage::upgrade::fixer::FixError;
use crate::storage::upgrade::nbt::child;
use crate::storage::upgrade::walk;

/// In every block state of `block`, moves the property `old` to `new` with `value`.
pub(super) fn rename(
    chunk: &mut NbtCompound,
    block: &str,
    (old, new): (&str, &str),
    value: fn(Nbt) -> Nbt,
) -> Result<(), FixError> {
    walk::block_states(chunk, &mut |state| {
        if state.get("Name").and_then(Nbt::as_str) != Some(block) {
            return Ok(());
        }
        child(state, "Properties", |p| {
            if let Some(v) = p.remove(old) {
                p.insert(new, value(v));
            }
            Ok(())
        })
    })
}
