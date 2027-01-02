//! The vehicle of a player, as chunk data writes it.

use orewyn_shared::world::BoatKind;

use super::{VanillaContainers, decode};
use crate::convert::{boat, entities, minecart};
use crate::entity::Entity;
use crate::model::item::{SavedVehicle, VehicleFormat};
use crate::wire::{NbtCompound, encode_to_vec};

const WHAT: &str = "the vehicle of a player";

fn uuid_of(nbt: &NbtCompound) -> Option<[u8; 16]> {
    let mut uuid = [0; 16];
    let parts = uuid.as_chunks_mut::<4>().0.iter_mut();
    for (out, part) in parts.zip(Entity::decode(nbt).base.uuid?) {
        *out = part.to_be_bytes();
    }
    Some(uuid)
}

impl VehicleFormat for VanillaContainers {
    fn stow_vehicle(
        &self,
        vehicle: &SavedVehicle,
        fallback: [u8; 16],
    ) -> Option<(Vec<u8>, [u8; 16])> {
        let written = match vehicle {
            SavedVehicle::Boat(saved) => boat::compound(saved, WHAT),
            SavedVehicle::Cart(saved) => minecart::compound(saved, WHAT),
            SavedVehicle::Entity(saved) => entities::compound::write(saved, WHAT),
        };
        let mut c = written
            .inspect_err(|e| tracing::error!(exception.message = %e, "a vehicle was not stored"))
            .ok()?;
        let uuid = uuid_of(&c).unwrap_or_else(|| {
            let mut entity = Entity::decode(&c);
            let mut parts = [0; 4];
            for (out, part) in parts.iter_mut().zip(fallback.as_chunks::<4>().0) {
                *out = i32::from_be_bytes(*part);
            }
            entity.base.uuid = Some(parts);
            c = entity.encode();
            fallback
        });
        Some((encode_to_vec(&c), uuid))
    }

    fn unstow_vehicle(&self, nbt: &[u8]) -> Option<(SavedVehicle, [u8; 16])> {
        let c = decode(nbt);
        let uuid = uuid_of(&c)?;
        let id = c.get("id")?.as_str()?;
        let vehicle = if BoatKind::of(id).is_some() {
            SavedVehicle::Boat(Box::new(boat::boat(&c)?))
        } else if let Some(cart) = minecart::cart(&c) {
            SavedVehicle::Cart(Box::new(cart))
        } else {
            SavedVehicle::Entity(Box::new(entities::compound::read(&c)?))
        };
        Some((vehicle, uuid))
    }
}
