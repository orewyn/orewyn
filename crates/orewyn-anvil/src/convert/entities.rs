//! The entities that the kernel runs or keeps, in the entity list of a chunk. The falling
//! blocks, minecarts and placed entities have their own readers, which get what is left.

use crate::wire::{Nbt, NbtCompound};
use orewyn_shared::world::SavedEntity;

use super::entity_list;
use crate::error::AnvilError;

mod bullet;
mod cloud;
pub(crate) mod compound;
mod effects;
mod shot;
mod state;
mod tame;

/// The key of what only Orewyn keeps of an entity. Vanilla leaves it out when it saves.
const MARK: &str = "orewyn";

/// The types that are chunk data of another kind, unless Orewyn marked the entity.
const ELSEWHERE: [&str; 8] = [
    "falling_block",
    "tnt",
    "armor_stand",
    "item_frame",
    "glow_item_frame",
    "painting",
    "end_crystal",
    "cushion",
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

/// Takes them out of the entity list. One that cannot be read stays where it is.
pub(super) fn read(chunk: &mut NbtCompound) -> Option<Vec<SavedEntity>> {
    entity_list::take(chunk, one)
}

/// Puts them back into the entity list. A list that is stated and empty is written too, so
/// that the entity file of the chunk goes.
pub(super) fn write(
    entities: Option<&[SavedEntity]>,
    out: &mut NbtCompound,
    what: &str,
) -> Result<(), AnvilError> {
    entity_list::append(entities, out, what, |entity| compound::write(entity, what))
}
