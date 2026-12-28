//! Item and block renames, in the places where block entities and items name them.

use crate::wire::{Nbt, NbtCompound};

use crate::storage::upgrade::fixer::FixError;
use crate::storage::upgrade::nbt::{child, each};

use super::util::{map_list, rename_at, rename_tag, str_at};

/// Renames the item of a stack and the items that a decorated pot component names.
pub(crate) fn item(c: &mut NbtCompound, table: &[(&str, &str)]) -> Result<(), FixError> {
    rename_at(c, "id", table);
    child(c, "components", |m| {
        map_list(m, "minecraft:pot_decorations", |t| rename_tag(t, table));
        Ok(())
    })
}

/// Renames the items that a decorated pot block entity names.
pub(crate) fn pot_sherds(c: &mut NbtCompound, table: &[(&str, &str)]) {
    map_list(c, "sherds", |t| rename_tag(t, table));
}

/// Renames the items that a decorated pot names and the block that a jigsaw turns into.
/// A moving piston's state is renamed by the block steps.
#[expect(clippy::unnecessary_wraps, reason = "a `Fixer` hook")]
pub(crate) fn block_entity(c: &mut NbtCompound, table: &[(&str, &str)]) -> Result<(), FixError> {
    pot_sherds(c, table);
    if let Some(Nbt::String(state)) = c.get_mut("final_state") {
        rename_state(state, table);
    }
    Ok(())
}

/// [`item`] and [`item_blocks`], for an item that is also a block.
pub(crate) fn item_and_blocks(c: &mut NbtCompound, table: &[(&str, &str)]) -> Result<(), FixError> {
    item(c, table)?;
    item_blocks(c, table)
}

/// Renames the blocks that an item may break or be placed on, in either format.
fn item_blocks(c: &mut NbtCompound, table: &[(&str, &str)]) -> Result<(), FixError> {
    child(c, "tag", |tag| {
        for key in ["CanDestroy", "CanPlaceOn"] {
            map_list(tag, key, |t| {
                if let Nbt::String(state) = t {
                    rename_state(state, table);
                }
            });
        }
        Ok(())
    })?;
    child(c, "components", |m| {
        for key in ["minecraft:can_break", "minecraft:can_place_on"] {
            if let Some(Nbt::List(_)) = m.get(key) {
                each(m, key, |p| predicate(p, table))?;
            } else {
                child(m, key, |p| {
                    predicate(p, table)?;
                    each(p, "predicates", |p| predicate(p, table))
                })?;
            }
        }
        Ok(())
    })
}

#[expect(clippy::unnecessary_wraps, reason = "a `Fixer` hook")]
fn predicate(c: &mut NbtCompound, table: &[(&str, &str)]) -> Result<(), FixError> {
    if str_at(c, "blocks").is_some() {
        rename_at(c, "blocks", table);
    } else {
        map_list(c, "blocks", |t| rename_tag(t, table));
    }
    Ok(())
}

/// Renames the block of `name[properties]{nbt}`.
fn rename_state(state: &mut String, table: &[(&str, &str)]) {
    let end = state.find(['[', '{']).unwrap_or(state.len());
    let mut name = Nbt::String(state[..end].to_owned());
    rename_tag(&mut name, table);
    if let Nbt::String(name) = name {
        state.replace_range(..end, &name);
    }
}
