//! The equipment of a mob in vanilla's NBT: `equipment`, `drop_chances` and `CanPickUpLoot`.

use super::read_stack;
use crate::convert::EQUIPMENT_SLOTS;
use crate::items::{VanillaContainers, int, read_slots, write_slots};
use crate::model::item::{DROP_CHANCE, Gear, GearFormat, ItemStack, ItemTable, Mount};
use crate::wire::{Nbt, NbtCompound, encode_to_vec};

const EQUIPMENT: &str = "equipment";
const CHANCES: &str = "drop_chances";
const PICKS_UP: &str = "CanPickUpLoot";
const CHEST: &str = "ChestedHorse";
const ITEMS: &str = "Items";
const INVENTORY: &str = "Inventory";

/// The keys of `equipment`, in the order of [`Gear::items`].
fn keys() -> impl Iterator<Item = &'static str> {
    EQUIPMENT_SLOTS.into_iter().chain(["body", "saddle"])
}

impl GearFormat for VanillaContainers {
    fn gear(&self, table: &ItemTable, mut nbt: &[u8]) -> Option<Gear> {
        read(table, &NbtCompound::decode_stored(&mut nbt).ok()?)
    }

    fn with_gear(&self, nbt: &[u8], gear: &Gear) -> Vec<u8> {
        write(nbt, gear)
    }

    fn mount(&self, mut nbt: &[u8]) -> Mount {
        let entity = NbtCompound::decode_stored(&mut nbt).unwrap_or_default();
        let set = |key| matches!(entity.get(key), Some(Nbt::Byte(v)) if *v != 0);
        Mount {
            tame: set("Tame"),
            owned: entity.get("Owner").is_some(),
            chest: set(CHEST),
        }
    }

    fn with_chest(&self, mut nbt: &[u8], carries: bool) -> Vec<u8> {
        let mut entity = NbtCompound::decode_stored(&mut nbt).unwrap_or_default();
        entity.insert(CHEST, Nbt::Byte(carries.into()));
        encode_to_vec(&entity)
    }

    fn chest_items(&self, table: &ItemTable, mut nbt: &[u8]) -> Vec<(u8, ItemStack)> {
        let entity = NbtCompound::decode_stored(&mut nbt).unwrap_or_default();
        read_slots(table, entity.get(ITEMS))
    }

    fn with_chest_items(&self, nbt: &[u8], items: &[(u8, ItemStack)]) -> Vec<u8> {
        with_list(nbt, ITEMS, items)
    }

    fn carried_items(&self, table: &ItemTable, mut nbt: &[u8]) -> Vec<(u8, ItemStack)> {
        let entity = NbtCompound::decode_stored(&mut nbt).unwrap_or_default();
        let Some(Nbt::List(list)) = entity.get(INVENTORY) else {
            return Vec::new();
        };
        (0..)
            .zip(list.items())
            .filter_map(|(at, c)| {
                let c = c.as_compound()?;
                let slot = int(c.get("Slot")).and_then(|s| u8::try_from(s).ok());
                Some((slot.unwrap_or(at), read_stack(table, c)?))
            })
            .collect()
    }

    fn with_carried_items(&self, nbt: &[u8], items: &[(u8, ItemStack)]) -> Vec<u8> {
        with_list(nbt, INVENTORY, items)
    }
}

/// `nbt` with `items` as its list `key`.
fn with_list(mut nbt: &[u8], key: &str, items: &[(u8, ItemStack)]) -> Vec<u8> {
    let mut entity = NbtCompound::decode_stored(&mut nbt).unwrap_or_default();
    if items.is_empty() {
        entity.remove(key);
    } else {
        let slots = items.iter().map(|(slot, stack)| (*slot, stack));
        entity.insert(key, write_slots(slots));
    }
    encode_to_vec(&entity)
}

/// The gear of an entity.
fn read(table: &ItemTable, entity: &NbtCompound) -> Option<Gear> {
    let equipment = entity.get(EQUIPMENT).and_then(Nbt::as_compound);
    let chances = entity.get(CHANCES).and_then(Nbt::as_compound);
    let mut gear = Gear {
        picks_up: matches!(entity.get(PICKS_UP), Some(Nbt::Byte(1))),
        ..Gear::default()
    };
    for (index, key) in keys().enumerate() {
        if let Some(stack) = equipment.and_then(|e| e.get(key)) {
            gear.items[index] = Some(read_stack(table, stack.as_compound()?)?);
        }
        if let Some(Nbt::Float(chance)) = chances.and_then(|c| c.get(key)) {
            gear.chances[index] = *chance;
        }
    }
    (gear.picks_up || gear.items.iter().any(Option::is_some)).then_some(gear)
}

/// Writes `gear` into an entity.
fn write(mut bytes: &[u8], gear: &Gear) -> Vec<u8> {
    let empty = bytes.is_empty();
    let mut entity = NbtCompound::decode_stored(&mut bytes).unwrap_or_default();
    let compound = |key| entity.get(key).and_then(Nbt::as_compound).cloned();
    let mut equipment = compound(EQUIPMENT).unwrap_or_default();
    let mut chances = compound(CHANCES).unwrap_or_default();
    for (index, key) in keys().enumerate() {
        match &gear.items[index] {
            Some(stack) => {
                equipment.insert(key, Nbt::Compound(stack.to_nbt()));
            }
            None => {
                equipment.remove(key);
            }
        }
        let chance = gear.chances[index];
        if chance.to_bits() == DROP_CHANCE.to_bits() {
            chances.remove(key);
        } else {
            chances.insert(key, Nbt::Float(chance));
        }
    }
    for (key, value) in [(EQUIPMENT, equipment), (CHANCES, chances)] {
        if value.is_empty() {
            entity.remove(key);
        } else {
            entity.insert(key, Nbt::Compound(value));
        }
    }
    if gear.picks_up {
        entity.insert(PICKS_UP, Nbt::Byte(1));
    } else if entity.get(PICKS_UP).is_some() {
        entity.insert(PICKS_UP, Nbt::Byte(0));
    }
    if empty && entity.is_empty() {
        return Vec::new();
    }
    encode_to_vec(&entity)
}

#[cfg(test)]
mod tests;
