//! 4306: thrown splash and lingering potions are two entities.

use crate::protocol::NbtCompound;

use crate::storage::upgrade::block_entities::util::{
    compound_at, ensure_namespaced, is_id, str_at, text_tag,
};
use crate::storage::upgrade::fixer::{FixError, Fixer};

pub(crate) const FIXER: Fixer = Fixer {
    entity: Some(entity),
    ..Fixer::new(4306, "thrown potions")
};

#[expect(clippy::unnecessary_wraps, reason = "a `Fixer` hook")]
fn entity(c: &mut NbtCompound) -> Result<(), FixError> {
    if !is_id(c, "minecraft:potion") {
        return Ok(());
    }
    let item = compound_at(c, "Item")
        .and_then(|item| str_at(item, "id"))
        .map(ensure_namespaced);
    let id = if item.as_deref() == Some("minecraft:lingering_potion") {
        "minecraft:lingering_potion"
    } else {
        "minecraft:splash_potion"
    };
    c.insert("id", text_tag(id));
    Ok(())
}
