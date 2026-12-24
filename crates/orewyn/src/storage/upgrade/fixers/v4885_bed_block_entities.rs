//! Beds have no block entity: it leaves chunks and items.

use crate::protocol::{Nbt, NbtCompound};

use crate::storage::upgrade::block_entities::util::{compound_at, list, list_at, str_at};
use crate::storage::upgrade::fixer::{FixError, Fixer};
use crate::storage::upgrade::nbt::child;

pub(crate) const FIXER: Fixer = Fixer {
    chunk: Some(chunk),
    item: Some(item),
    ..Fixer::new(4885, "no bed block entities")
};

fn is_bed(c: &NbtCompound) -> bool {
    str_at(c, "id") == Some("minecraft:bed")
}

#[expect(clippy::unnecessary_wraps, reason = "a `Fixer` hook")]
fn chunk(c: &mut NbtCompound) -> Result<(), FixError> {
    if let Some(entities) = list_at(c, "block_entities") {
        let kept = entities
            .iter()
            .filter(|e| !e.as_compound().is_some_and(is_bed))
            .cloned()
            .collect::<Vec<Nbt>>();
        c.insert("block_entities", list(kept));
    }
    Ok(())
}

fn item(c: &mut NbtCompound) -> Result<(), FixError> {
    child(c, "components", |m| {
        if compound_at(m, "minecraft:block_entity_data").is_some_and(is_bed) {
            m.remove("minecraft:block_entity_data");
        }
        Ok(())
    })
}
