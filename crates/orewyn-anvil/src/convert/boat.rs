//! The boats in the entity list of a chunk.

use crate::wire::{NbtCompound, encode_to_vec};
use orewyn_shared::world::{BoatKind, SavedBoat};

use super::entities::compound::{passengers, riders};
use super::{entity_list, leash};
use crate::entity::Entity;
use crate::error::AnvilError;

/// Takes the boats out of the entity list, each with its riders.
pub(super) fn read(chunk: &mut NbtCompound) -> Option<Vec<SavedBoat>> {
    entity_list::take(chunk, boat)
}

pub(crate) fn boat(nbt: &NbtCompound) -> Option<SavedBoat> {
    let mut entity = Entity::decode(nbt);
    let kind = BoatKind::of(entity.id.as_deref()?)?;
    // One with a rider that cannot be read stays where it is, so that nothing is lost.
    let riders = riders(nbt)?;
    entity.passengers.clear();
    Some(SavedBoat {
        kind,
        position: entity.base.pos?.into(),
        motion: entity.base.motion.unwrap_or_default().into(),
        rotation: entity.base.rotation.unwrap_or_default().into(),
        nbt: encode_to_vec(&entity.encode()),
        leash: leash::read(nbt),
        riders,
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

pub(crate) fn compound(boat: &SavedBoat, what: &str) -> Result<NbtCompound, AnvilError> {
    let mut entity = entity_list::loaded(&boat.nbt, what, "a boat")?;
    entity.id = Some(boat.kind.id().to_owned());
    entity.base.pos = Some(boat.position.into());
    entity.base.motion = Some(boat.motion.into());
    entity.base.rotation = Some(boat.rotation.into());
    entity.passengers = passengers(&boat.riders, what)?;
    let mut out = entity.encode();
    leash::write(&mut out, boat.leash);
    Ok(out)
}
