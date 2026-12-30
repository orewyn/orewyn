//! The boats in the entity list of a chunk.

use crate::wire::{NbtCompound, encode_to_vec};
use orewyn_shared::world::{BoatKind, SavedBoat};

use super::{entity_list, leash};
use crate::entity::Entity;
use crate::error::AnvilError;

/// Takes the boats out of the entity list. A boat with riders stays where it is, so that
/// nothing of them is lost.
pub(super) fn read(chunk: &mut NbtCompound) -> Option<Vec<SavedBoat>> {
    entity_list::take(chunk, boat)
}

pub(super) fn boat(nbt: &NbtCompound) -> Option<SavedBoat> {
    let entity = Entity::decode(nbt);
    let kind = BoatKind::of(entity.id.as_deref()?)?;
    if !entity.passengers.is_empty() {
        return None;
    }
    Some(SavedBoat {
        kind,
        position: entity.base.pos?.into(),
        motion: entity.base.motion.unwrap_or_default().into(),
        rotation: entity.base.rotation.unwrap_or_default().into(),
        nbt: encode_to_vec(&entity.encode()),
        leash: leash::read(nbt),
    })
}

/// Puts the boats back into the entity list.
pub(super) fn write(
    boats: Option<&[SavedBoat]>,
    out: &mut NbtCompound,
    what: &str,
) -> Result<(), AnvilError> {
    entity_list::append(boats, out, what, |boat| compound(boat, what))
}

pub(super) fn compound(boat: &SavedBoat, what: &str) -> Result<NbtCompound, AnvilError> {
    let mut entity = entity_list::loaded(&boat.nbt, what, "a boat")?;
    entity.id = Some(boat.kind.id().to_owned());
    entity.base.pos = Some(boat.position.into());
    entity.base.motion = Some(boat.motion.into());
    entity.base.rotation = Some(boat.rotation.into());
    let mut out = entity.encode();
    leash::write(&mut out, boat.leash);
    Ok(out)
}
