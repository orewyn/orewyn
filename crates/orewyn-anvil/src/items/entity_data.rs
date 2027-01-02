//! An entity or a player as vanilla's `saveWithoutId` writes it.

use orewyn_shared::world::{BlockRegistry, SavedBoat, SavedEntity, SavedFall, SavedPlaced};
use uuid::Uuid;

use super::VanillaContainers;
use crate::PlayerData;
use crate::convert::entities::compound;
use crate::convert::{
    PLUGIN_VALUES, boat_compound, boat_of, fall_compound, fall_of, placed_compound, placed_of,
};
use crate::model::SavedPlayer;
use crate::model::item::DataFormat;
use crate::tag::uuid_ints;
use crate::wire::{Nbt, NbtCompound, NbtList, encode_to_vec};

impl DataFormat for VanillaContainers {
    fn entity_data(&self, entity: &SavedEntity, health: Option<f32>) -> Option<Vec<u8>> {
        let mut data = compound::write(entity, "the data of an entity").ok()?;
        unmark(&mut data);
        data.remove("id");
        if let Some(health) = health {
            data.insert("Health", Nbt::Float(health));
        }
        Some(encode_to_vec(&data))
    }

    fn entity_of_data(&self, old: &SavedEntity, data: &[u8]) -> Option<SavedEntity> {
        let whole = compound::write(old, "the data of an entity").ok()?;
        let mut new = crate::model::compound(data).ok()?;
        keep(&mut new, &whole, &["id", "orewyn", "Passengers"]);
        compound::read(&new)
    }

    fn placed_data(&self, placed: &SavedPlaced) -> Option<Vec<u8>> {
        let mut data = placed_compound(placed)?;
        data.remove("id");
        data.remove(PLUGIN_VALUES);
        Some(encode_to_vec(&data))
    }

    fn placed_of_data(&self, old: &SavedPlaced, data: &[u8]) -> Option<SavedPlaced> {
        let whole = placed_compound(old)?;
        let mut new = crate::model::compound(data).ok()?;
        keep(
            &mut new,
            &whole,
            &["id", "UUID", PLUGIN_VALUES, "Passengers"],
        );
        placed_of(&new)
    }

    fn boat_data(&self, boat: &SavedBoat, uuid: Uuid) -> Option<Vec<u8>> {
        let mut data = boat_compound(boat, "the data of a boat").ok()?;
        data.remove("id");
        let parts = uuid_ints(*uuid.as_bytes()).to_vec();
        data.insert("UUID", Nbt::IntArray(parts));
        Some(encode_to_vec(&data))
    }

    fn boat_of_data(&self, old: &SavedBoat, data: &[u8]) -> Option<SavedBoat> {
        let whole = boat_compound(old, "the data of a boat").ok()?;
        let mut new = crate::model::compound(data).ok()?;
        keep(&mut new, &whole, &["id", "UUID", "Passengers"]);
        let new = boat_of(&new)?;
        Some(SavedBoat {
            riders: old.riders.clone(),
            leash: old.leash,
            ..new
        })
    }

    fn fall_data(&self, blocks: &BlockRegistry, fall: &SavedFall, uuid: Uuid) -> Option<Vec<u8>> {
        let mut data = fall_compound(blocks, fall, "the data of a falling block").ok()?;
        data.remove("id");
        let parts = uuid_ints(*uuid.as_bytes()).to_vec();
        data.insert("UUID", Nbt::IntArray(parts));
        Some(encode_to_vec(&data))
    }

    fn fall_of_data(
        &self,
        blocks: &BlockRegistry,
        old: &SavedFall,
        data: &[u8],
    ) -> Option<SavedFall> {
        let whole = fall_compound(blocks, old, "the data of a falling block").ok()?;
        let mut new = crate::model::compound(data).ok()?;
        keep(&mut new, &whole, &["id", "UUID", "Passengers"]);
        fall_of(blocks, &new, "the data of a falling block")
    }

    fn player_data(&self, player: &SavedPlayer, uuid: Uuid) -> Vec<u8> {
        let mut data = PlayerData::of(player).to_nbt();
        if let Some(held) = selected(&data) {
            data.insert("SelectedItem", Nbt::Compound(held));
        }
        let parts = uuid_ints(*uuid.as_bytes()).to_vec();
        data.insert("UUID", Nbt::IntArray(parts));
        encode_to_vec(&data)
    }

    fn block_entity_data(&self, mut block_entity: &[u8], position: [i32; 3]) -> Option<Vec<u8>> {
        let mut data = NbtCompound::decode_stored(&mut block_entity).ok()?;
        for (key, value) in ["x", "y", "z"].into_iter().zip(position) {
            data.insert(key, Nbt::Int(value));
        }
        Some(encode_to_vec(&data))
    }
}

/// Makes `keys` of `new` what they are in `old`, present or not.
fn keep(new: &mut NbtCompound, old: &NbtCompound, keys: &[&str]) {
    for &key in keys {
        new.remove(key);
        if let Some(kept) = old.get(key) {
            new.insert(key, kept.clone());
        }
    }
}

/// Takes out of an entity and its riders what only Orewyn keeps.
fn unmark(data: &mut NbtCompound) {
    data.remove("orewyn");
    if let Some(Nbt::List(riders)) = data.get("Passengers") {
        let riders = riders.items().iter().cloned().map(|mut rider| {
            if let Nbt::Compound(rider) = &mut rider {
                unmark(rider);
            }
            rider
        });
        if let Ok(riders) = NbtList::new(riders.collect()) {
            data.insert("Passengers", Nbt::List(riders));
        }
    }
}

/// The stack in the selected hotbar slot, without its slot.
fn selected(data: &NbtCompound) -> Option<NbtCompound> {
    let Some(Nbt::Int(slot)) = data.get("SelectedItemSlot") else {
        return None;
    };
    let Some(Nbt::List(items)) = data.get("Inventory") else {
        return None;
    };
    let mut items = items.items().iter().filter_map(Nbt::as_compound);
    let at =
        |c: &&NbtCompound| matches!(c.get("Slot"), Some(Nbt::Byte(v)) if i32::from(*v) == *slot);
    let mut held = items.find(at)?.clone();
    held.remove("Slot");
    Some(held)
}
