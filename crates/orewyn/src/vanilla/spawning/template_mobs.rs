//! The mobs of structure templates, which generation writes into the entity list of a new
//! chunk ([ADR i0209](../../../../../docs/adr/i0209-plugin-mobs-of-structure-templates.md)).

use orewyn_shared::world::provider::ENTITIES_KEY;
use orewyn_shared::world::spawning::{NewMob, SpawnRule};

use super::data::strip;
use crate::wire::{Nbt, NbtCompound};

/// The mobs in `opaque` that a rule of `rules` looks like. Of two rules for one type the
/// first counts.
pub(super) fn read(opaque: &[u8], rules: &[&SpawnRule]) -> Vec<NewMob> {
    let mut input = opaque;
    let Ok(chunk) = NbtCompound::decode_stored(&mut input) else {
        return Vec::new();
    };
    let Some(Nbt::List(entities)) = chunk.get(ENTITIES_KEY) else {
        return Vec::new();
    };
    entities
        .items()
        .iter()
        .filter_map(|entity| mob(entity.as_compound()?, rules))
        .collect()
}

fn mob(entity: &NbtCompound, rules: &[&SpawnRule]) -> Option<NewMob> {
    let Nbt::String(id) = entity.get("id")? else {
        return None;
    };
    let id = strip(id);
    let rule = rules.iter().position(|r| r.looks == id)?;
    let Nbt::List(at) = entity.get("Pos")? else {
        return None;
    };
    let &[Nbt::Double(x), Nbt::Double(y), Nbt::Double(z)] = at.items() else {
        return None;
    };
    let yaw = match entity.get("Rotation") {
        Some(Nbt::List(turn)) => match turn.items().first() {
            Some(&Nbt::Float(yaw)) => yaw,
            _ => 0.0,
        },
        _ => 0.0,
    };
    Some(NewMob {
        kind: id.to_owned(),
        position: [x, y, z],
        yaw,
        // A mob of a structure is persistent, so it has no body of the spawn cycle. Its
        // type may also be one that the cycle does not know, such as a villager.
        width: 0.0,
        height: 0.0,
        rule: Some(rule),
        looks: None,
    })
}
