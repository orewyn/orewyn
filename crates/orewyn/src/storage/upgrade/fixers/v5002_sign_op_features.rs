//! Signs from before this may run operator commands, so they say so.

use crate::protocol::NbtCompound;

use crate::storage::upgrade::block_entities::util::{bool_tag, str_at};
use crate::storage::upgrade::fixer::{FixError, Fixer};

pub(crate) const FIXER: Fixer = Fixer {
    block_entity: Some(block_entity),
    ..Fixer::new(5002, "sign operator features")
};

#[expect(clippy::unnecessary_wraps, reason = "a `Fixer` hook")]
fn block_entity(c: &mut NbtCompound) -> Result<(), FixError> {
    if matches!(
        str_at(c, "id"),
        Some("minecraft:sign" | "minecraft:hanging_sign")
    ) {
        c.insert("allow_op_features", bool_tag(true));
    }
    Ok(())
}
