//! An entity or a player as vanilla's `saveWithoutId` writes it.

use orewyn_shared::world::SavedEntity;

use super::VanillaContainers;
use crate::model::SavedPlayer;
use crate::model::item::DataFormat;
use crate::storage::anvil::PlayerData;
use crate::storage::anvil::convert::entities::compound;
use crate::wire::{Nbt, NbtCompound, NbtList};

impl DataFormat for VanillaContainers {
    fn entity_data(&self, entity: &SavedEntity) -> Option<NbtCompound> {
        let mut data = compound::write(entity, "the data of an entity").ok()?;
        unmark(&mut data);
        data.remove("id");
        Some(data)
    }

    fn player_data(&self, player: &SavedPlayer) -> NbtCompound {
        let mut data = PlayerData::of(player).to_nbt();
        if let Some(held) = selected(&data) {
            data.insert("SelectedItem", Nbt::Compound(held));
        }
        data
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
