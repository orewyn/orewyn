//! What a block placed from an item takes from its components, as vanilla does: first
//! `block_entity_data`, then the components that the block entity's type reads. The rest
//! stays in the block entity's `components`. It is the reverse of `held::picked`.

use crate::model::item::{ItemTable, PlacedBlock};
use crate::wire::{Nbt, NbtCompound, encode_to_vec};

use super::held::{CONTAINER, CUSTOM_NAME};
use super::{decode, int, read_stack, write_slots};

const DATA: &str = "minecraft:block_entity_data";
const STATE: &str = "minecraft:block_state";
const WAXED: &str = "minecraft:waxed";

/// The keys of `block_entity_data` that the item does not decide.
const NOT_APPLIED: [&str; 5] = ["id", "x", "y", "z", "keepPacked"];

/// The key of the block entity that holds a component, if its type reads the component.
fn key_of(block_entity: &str, component: &str) -> Option<&'static str> {
    let skull = block_entity == "minecraft:skull";
    let sign = matches!(block_entity, "minecraft:sign" | "minecraft:hanging_sign");
    Some(match component {
        CUSTOM_NAME if skull => "custom_name",
        CUSTOM_NAME => "CustomName",
        "minecraft:profile" if skull => "profile",
        "minecraft:note_block_sound" if skull => "note_block_sound",
        "minecraft:banner_patterns" if block_entity == "minecraft:banner" => "patterns",
        "minecraft:pot_decorations" if block_entity == "minecraft:decorated_pot" => "sherds",
        "minecraft:bees" if block_entity == "minecraft:beehive" => "bees",
        "minecraft:sign_text_front" if sign => "front_text",
        "minecraft:sign_text_back" if sign => "back_text",
        WAXED if sign => "is_waxed",
        "minecraft:lock" => "lock",
        _ => return None,
    })
}

/// Fills the slots, or the one stack of a decorated pot. False if the block holds no items.
fn fill(table: &ItemTable, entity: &mut NbtCompound, block: &PlacedBlock<'_>, list: &Nbt) -> bool {
    let pot = block.block_entity == "minecraft:decorated_pot";
    let slots = if pot { 1 } else { block.slots };
    let Nbt::List(list) = list else {
        return false;
    };
    let items: Vec<_> = list
        .items()
        .iter()
        .filter_map(Nbt::as_compound)
        .filter_map(|entry| {
            let slot = u8::try_from(int(entry.get("slot"))?).ok()?;
            let item = entry.get("item")?.as_compound()?;
            let stack = read_stack(table, item)?;
            (slot < slots).then_some((slot, stack, item))
        })
        .collect();
    let Some((_, _, first)) = items.first() else {
        return false;
    };
    if pot {
        entity.insert("item", Nbt::Compound((*first).clone()));
    } else {
        let items = items.iter().map(|(slot, stack, _)| (*slot, stack));
        entity.insert("Items", write_slots(items));
    }
    true
}

pub(super) fn from_item(
    table: &ItemTable,
    old: &[u8],
    block: &PlacedBlock<'_>,
    components: &[u8],
) -> Option<Vec<u8>> {
    let components = decode(components);
    let mut entity = decode(old);
    let mut changed = false;
    // Data of another type of block entity is not applied.
    let data = components
        .get(DATA)
        .and_then(Nbt::as_compound)
        .filter(|d| block.data && d.get("id").and_then(Nbt::as_str) == Some(block.block_entity));
    for (key, value) in data.into_iter().flat_map(NbtCompound::iter) {
        if !NOT_APPLIED.contains(&key) {
            entity.insert(key, value.clone());
            changed = true;
        }
    }
    let mut kept = entity
        .get("components")
        .and_then(Nbt::as_compound)
        .cloned()
        .unwrap_or_default();
    let mut keeps = false;
    for (component, value) in components.iter() {
        // A removed component (`!name`) is not something that the block holds.
        if component == DATA || component == STATE || component.starts_with('!') {
            continue;
        }
        if component == CONTAINER && fill(table, &mut entity, block, value) {
            changed = true;
        } else if let Some(key) = key_of(block.block_entity, component) {
            // The component says it by being there, the block entity by a flag.
            let flag = component == WAXED;
            entity.insert(key, if flag { Nbt::Byte(1) } else { value.clone() });
            changed = true;
        } else if component != CONTAINER {
            kept.insert(component, value.clone());
            keeps = true;
        }
    }
    if keeps {
        entity.insert("components", Nbt::Compound(kept));
    }
    if !(changed || keeps) {
        return None;
    }
    entity.insert("id", Nbt::String(block.block_entity.to_owned()));
    Some(encode_to_vec(&entity))
}

pub(super) fn kept_state(components: &[u8]) -> Vec<(String, String)> {
    let components = decode(components);
    let state = components.get(STATE).and_then(Nbt::as_compound);
    state
        .into_iter()
        .flat_map(NbtCompound::iter)
        .filter_map(|(property, value)| Some((property.to_owned(), value.as_str()?.to_owned())))
        .collect()
}

#[cfg(test)]
mod tests;
