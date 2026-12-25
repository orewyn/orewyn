//! The equipment of a mob in vanilla's NBT: `equipment`, `drop_chances` and `CanPickUpLoot`.

use super::super::convert::EQUIPMENT_SLOTS;
use super::VanillaContainers;
use super::stack::read_stack;
use crate::model::item::{DROP_CHANCE, Gear, GearFormat, ItemTable};
use crate::wire::{Nbt, NbtCompound, encode_to_vec};

const EQUIPMENT: &str = "equipment";
const CHANCES: &str = "drop_chances";
const PICKS_UP: &str = "CanPickUpLoot";

impl GearFormat for VanillaContainers {
    fn gear(&self, table: &ItemTable, mut nbt: &[u8]) -> Option<Gear> {
        read(table, &NbtCompound::decode_stored(&mut nbt).ok()?)
    }

    fn with_gear(&self, nbt: &[u8], gear: &Gear) -> Vec<u8> {
        write(nbt, gear)
    }
}

/// The gear of an entity.
fn read(table: &ItemTable, entity: &NbtCompound) -> Option<Gear> {
    let equipment = entity.get(EQUIPMENT).and_then(Nbt::as_compound);
    let chances = entity.get(CHANCES).and_then(Nbt::as_compound);
    let mut gear = Gear {
        picks_up: matches!(entity.get(PICKS_UP), Some(Nbt::Byte(1))),
        ..Gear::default()
    };
    for (index, key) in EQUIPMENT_SLOTS.iter().enumerate() {
        if let Some(stack) = equipment.and_then(|e| e.get(key)) {
            gear.items[index] = Some(read_stack(table, stack.as_compound()?)?);
        }
        if let Some(Nbt::Float(chance)) = chances.and_then(|c| c.get(key)) {
            gear.chances[index] = *chance;
        }
    }
    (gear.picks_up || gear.items.iter().any(Option::is_some)).then_some(gear)
}

/// Writes `gear` into an entity. The slots that orewyn does not run, such as `saddle` and `body`, stay as they are.
fn write(mut bytes: &[u8], gear: &Gear) -> Vec<u8> {
    let empty = bytes.is_empty();
    let mut entity = NbtCompound::decode_stored(&mut bytes).unwrap_or_default();
    let compound = |key| entity.get(key).and_then(Nbt::as_compound).cloned();
    let mut equipment = compound(EQUIPMENT).unwrap_or_default();
    let mut chances = compound(CHANCES).unwrap_or_default();
    for (index, key) in EQUIPMENT_SLOTS.iter().enumerate() {
        match &gear.items[index] {
            Some(stack) => {
                equipment.insert(*key, Nbt::Compound(stack.to_nbt()));
            }
            None => {
                equipment.remove(key);
            }
        }
        let chance = gear.chances[index];
        if chance.to_bits() == DROP_CHANCE.to_bits() {
            chances.remove(key);
        } else {
            chances.insert(*key, Nbt::Float(chance));
        }
    }
    for (key, value) in [(EQUIPMENT, equipment), (CHANCES, chances)] {
        if value.iter().next().is_some() {
            entity.insert(key, Nbt::Compound(value));
        } else {
            entity.remove(key);
        }
    }
    if gear.picks_up {
        entity.insert(PICKS_UP, Nbt::Byte(1));
    } else if entity.get(PICKS_UP).is_some() {
        entity.insert(PICKS_UP, Nbt::Byte(0));
    }
    if empty && entity.iter().next().is_none() {
        return Vec::new();
    }
    encode_to_vec(&entity)
}

#[cfg(test)]
#[path = "gear/tests.rs"]
mod tests;
