//! The boats in the entity list of a chunk, which travels under [`ENTITIES_KEY`].

use crate::wire::{Nbt, NbtCompound, NbtList, encode_to_vec};
use orewyn_shared::world::{BoatKind, SavedBoat};

use super::bad;
use super::entities::compound::{LEASH, fence};
use crate::storage::anvil::ENTITIES_KEY;
use crate::storage::anvil::entity::Entity;
use crate::storage::anvil::error::AnvilError;

/// Takes the boats out of the entity list. A boat with riders stays where it is, so that
/// nothing of them is lost.
pub(super) fn read(chunk: &mut NbtCompound) -> Option<Vec<SavedBoat>> {
    let Some(Nbt::List(list)) = chunk.get(ENTITIES_KEY) else {
        return None;
    };
    let mut boats = Vec::new();
    let mut others = Vec::new();
    for item in list.items() {
        match item.as_compound().and_then(boat) {
            Some(b) => boats.push(b),
            None => others.push(item.clone()),
        }
    }
    if boats.is_empty() {
        return None;
    }
    // A subset of a list of compounds is one too.
    chunk.insert(ENTITIES_KEY, Nbt::List(NbtList::new(others).ok()?));
    Some(boats)
}

pub(super) fn boat(nbt: &NbtCompound) -> Option<SavedBoat> {
    let entity = Entity::decode(nbt);
    let kind = BoatKind::of(entity.id.as_deref()?)?;
    if !entity.passengers.is_empty() {
        return None;
    }
    Some(SavedBoat {
        kind,
        position: entity.base.pos?,
        motion: entity.base.motion.unwrap_or_default(),
        rotation: entity.base.rotation.unwrap_or_default(),
        nbt: encode_to_vec(&entity.encode()),
        leash: fence(nbt),
    })
}

/// Puts the boats back into the entity list.
pub(super) fn write(
    boats: Option<&[SavedBoat]>,
    out: &mut NbtCompound,
    what: &str,
) -> Result<(), AnvilError> {
    let Some(boats) = boats else {
        return Ok(());
    };
    let mut items = match out.get(ENTITIES_KEY) {
        Some(Nbt::List(list)) => list.items().to_vec(),
        _ => Vec::new(),
    };
    for boat in boats {
        items.push(Nbt::Compound(compound(boat, what)?));
    }
    let list = NbtList::new(items).map_err(|e| bad(what, e.to_string()))?;
    out.insert(ENTITIES_KEY, Nbt::List(list));
    Ok(())
}

pub(super) fn compound(boat: &SavedBoat, what: &str) -> Result<NbtCompound, AnvilError> {
    let mut entity = if boat.nbt.is_empty() {
        Entity::default()
    } else {
        let mut input = boat.nbt.as_slice();
        let nbt = NbtCompound::decode_stored(&mut input)
            .map_err(|e| bad(what, format!("a boat: {e}")))?;
        Entity::decode(&nbt)
    };
    entity.id = Some(boat.kind.id().to_owned());
    entity.base.pos = Some(boat.position);
    entity.base.motion = Some(boat.motion);
    entity.base.rotation = Some(boat.rotation);
    let mut out = entity.encode();
    // A leash to another entity has another form, which is written back as it was.
    if let Some(pos) = boat.leash {
        out.insert(LEASH, Nbt::IntArray(pos.to_vec()));
    } else if matches!(out.get(LEASH), Some(Nbt::IntArray(_))) {
        out.remove(LEASH);
    }
    Ok(out)
}
