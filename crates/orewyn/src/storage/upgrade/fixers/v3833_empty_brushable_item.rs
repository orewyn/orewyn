//! 1.20.5: a brushable block without an item no longer holds an empty stack.

use crate::protocol::NbtCompound;

use crate::storage::upgrade::block_entities::util::{
    compound_at, ensure_namespaced, int_at, str_at,
};
use crate::storage::upgrade::fixer::{FixError, Fixer};

pub(crate) const FIXER: Fixer = Fixer {
    block_entity: Some(block_entity),
    ..Fixer::new(3833, "empty brushable block item")
};

#[expect(clippy::unnecessary_wraps, reason = "a `Fixer` hook")]
fn block_entity(c: &mut NbtCompound) -> Result<(), FixError> {
    if str_at(c, "id") != Some("minecraft:brushable_block") {
        return Ok(());
    }
    let empty = compound_at(c, "item").is_some_and(|item| {
        let id = ensure_namespaced(str_at(item, "id").unwrap_or("air"));
        id == "minecraft:air" || int_at(item, "count") == Some(0)
    });
    if empty {
        c.remove("item");
    }
    Ok(())
}
