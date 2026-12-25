//! The entities that the kernel runs or keeps, in the entity list of a chunk, which travels
//! under [`ENTITIES_KEY`]. The falling blocks, minecarts and placed entities have their own
//! readers, which get what is left.

use crate::wire::{Nbt, NbtCompound, NbtList};
use orewyn_shared::world::SavedEntity;

use super::bad;
use crate::storage::anvil::ENTITIES_KEY;
use crate::storage::anvil::error::AnvilError;

pub(in crate::storage::anvil) mod compound;
mod effects;
mod shot;
mod state;
mod tame;

/// The key of what only orewyn keeps of an entity. Vanilla leaves it out when it saves.
const MARK: &str = "orewyn";

/// The types that are chunk data of another kind, unless orewyn marked the entity.
const ELSEWHERE: [&str; 7] = [
    "falling_block",
    "tnt",
    "armor_stand",
    "item_frame",
    "glow_item_frame",
    "painting",
    "end_crystal",
];

fn elsewhere(nbt: &NbtCompound) -> bool {
    let id = nbt.get("id").and_then(Nbt::as_str).unwrap_or_default();
    let name = id.strip_prefix("minecraft:").unwrap_or(id);
    ELSEWHERE.contains(&name)
        || name.ends_with("minecart")
        || orewyn_shared::world::BoatKind::of(id).is_some()
}

/// The entity of a compound that is one of these kinds.
pub(super) fn one(nbt: &NbtCompound) -> Option<SavedEntity> {
    let ours = nbt.get(MARK).is_some() || !elsewhere(nbt);
    ours.then(|| compound::read(nbt)).flatten()
}

/// The entity that the network NBT of one holds.
#[must_use]
pub fn saved_mob(mut nbt: &[u8]) -> Option<SavedEntity> {
    one(&NbtCompound::decode_stored(&mut nbt).ok()?)
}

/// Takes them out of the entity list. One that cannot be read stays where it is.
pub(super) fn read(chunk: &mut NbtCompound) -> Option<Vec<SavedEntity>> {
    let Some(Nbt::List(list)) = chunk.get(ENTITIES_KEY) else {
        return None;
    };
    let mut entities = Vec::new();
    let mut others = Vec::new();
    for item in list.items() {
        match item.as_compound().and_then(one) {
            Some(e) => entities.push(e),
            None => others.push(item.clone()),
        }
    }
    if entities.is_empty() {
        return None;
    }
    // A subset of a list of compounds is one too.
    chunk.insert(ENTITIES_KEY, Nbt::List(NbtList::new(others).ok()?));
    Some(entities)
}

/// Puts them back into the entity list. A list that is stated and empty is written too, so
/// that the entity file of the chunk goes.
pub(super) fn write(
    entities: Option<&[SavedEntity]>,
    out: &mut NbtCompound,
    what: &str,
) -> Result<(), AnvilError> {
    let Some(entities) = entities else {
        return Ok(());
    };
    let mut items = match out.get(ENTITIES_KEY) {
        Some(Nbt::List(list)) => list.items().to_vec(),
        _ => Vec::new(),
    };
    for entity in entities {
        items.push(Nbt::Compound(compound::write(entity, what)?));
    }
    let list = NbtList::new(items).map_err(|e| bad(what, e.to_string()))?;
    out.insert(ENTITIES_KEY, Nbt::List(list));
    Ok(())
}
