//! 3685: arrows hold the stack that they were shot as, and a trident keeps it in `item`.

use crate::protocol::{Nbt, NbtCompound};

use crate::storage::upgrade::block_entities::util::{compound, is_id, str_at, text_tag};
use crate::storage::upgrade::fixer::{FixError, Fixer};

pub(crate) const FIXER: Fixer = Fixer {
    entity: Some(entity),
    ..Fixer::new(3685, "arrow items")
};

#[expect(clippy::unnecessary_wraps, reason = "a `Fixer` hook")]
fn entity(c: &mut NbtCompound) -> Result<(), FixError> {
    if is_id(c, "minecraft:trident") {
        if let Some(stack) = c.remove("Trident") {
            c.insert("item", stack);
        }
        return Ok(());
    }
    let id = if is_id(c, "minecraft:spectral_arrow") {
        "minecraft:spectral_arrow"
    } else if !is_id(c, "minecraft:arrow") {
        return Ok(());
    } else if str_at(c, "Potion").unwrap_or("minecraft:empty") == "minecraft:empty" {
        "minecraft:arrow"
    } else {
        "minecraft:tipped_arrow"
    };
    let stack = compound([("id", text_tag(id)), ("Count", Nbt::Int(1))]);
    c.insert("item", stack);
    Ok(())
}
