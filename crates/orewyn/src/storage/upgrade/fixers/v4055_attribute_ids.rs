//! 1.21.2: attribute ids lose their `generic.`, `horse.`, `player.` and `zombie.`
//! prefixes.

use crate::protocol::{Nbt, NbtCompound};

use crate::storage::upgrade::block_entities::util::{
    ensure_namespaced, rename_key, str_at, text_tag,
};
use crate::storage::upgrade::fixer::{FixError, Fixer};
use crate::storage::upgrade::nbt::{child, each};

pub(crate) const FIXER: Fixer = Fixer {
    block_entity: Some(|_| Ok(())),
    item: Some(item),
    ..Fixer::new(4055, "attribute id prefixes")
};

fn strip(id: &str) -> String {
    let id = ensure_namespaced(id);
    ["generic.", "horse.", "player.", "zombie."]
        .iter()
        .find_map(|p| id.strip_prefix("minecraft:")?.strip_prefix(p))
        .map_or_else(|| id.clone(), |rest| format!("minecraft:{rest}"))
}

fn rename_id(c: &mut NbtCompound, key: &str, rename: fn(&str) -> String) {
    if let Some(Nbt::String(id)) = c.get(key) {
        let new = rename(id);
        c.insert(key, text_tag(new));
    }
}

/// Renames the attribute ids of a stack's modifiers.
pub(crate) fn item_attributes(
    c: &mut NbtCompound,
    rename: fn(&str) -> String,
) -> Result<(), FixError> {
    child(c, "components", |m| {
        child(m, "minecraft:attribute_modifiers", |a| {
            each(a, "modifiers", |modifier| {
                rename_id(modifier, "type", rename);
                Ok(())
            })
        })
    })
}

/// Renames the attribute ids of an entity.
pub(crate) fn entity_attributes(
    c: &mut NbtCompound,
    rename: fn(&str) -> String,
) -> Result<(), FixError> {
    if str_at(c, "id").is_some() {
        rename_key(c, "Attributes", "attributes");
    }
    each(c, "attributes", |a| {
        rename_key(a, "Name", "id");
        rename_id(a, "id", rename);
        Ok(())
    })
}

fn item(c: &mut NbtCompound) -> Result<(), FixError> {
    item_attributes(c, strip)
}

pub(crate) fn entity(c: &mut NbtCompound) -> Result<(), FixError> {
    entity_attributes(c, strip)
}
