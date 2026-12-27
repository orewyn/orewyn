//! An entity or a player as vanilla's `saveWithoutId` writes it.

use orewyn_shared::world::SavedEntity;
use uuid::Uuid;

use super::VanillaContainers;
use crate::model::SavedPlayer;
use crate::model::item::DataFormat;
use crate::storage::anvil::PlayerData;
use crate::storage::anvil::convert::entities::compound;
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
        for key in ["id", "orewyn", "Passengers"] {
            new.remove(key);
            if let Some(kept) = whole.get(key) {
                new.insert(key, kept.clone());
            }
        }
        compound::read(&new)
    }

    fn player_data(&self, player: &SavedPlayer, uuid: Uuid) -> Vec<u8> {
        let mut data = PlayerData::of(player).to_nbt();
        if let Some(held) = selected(&data) {
            data.insert("SelectedItem", Nbt::Compound(held));
        }
        let parts = uuid.as_bytes().as_chunks::<4>().0.iter();
        let parts = parts.map(|c| i32::from_be_bytes(*c)).collect();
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

/// Takes out of an entity and its riders what only orewyn keeps.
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
