//! Item stacks in vanilla's NBT: `id`, `count` and `components`, in the `Items` of a container
//! block entity and in a player file
//! ([ADR 0247](../../../docs/adr/0247-items-in-the-vanilla-format.md)).
//!
//! An item that the data does not have is left out, with a warning.

use super::block_data;
use crate::model::item::{
    ContainerData, ContainerFormat, FurnaceTimes, ItemStack, ItemTable, LoadedProjectile,
    PlacedBlock,
};
use crate::wire::{Encode, Nbt, NbtCompound};

pub(crate) use slots::{read_slots, write_slots};

const DAMAGE: &str = "minecraft:damage";

fn int(nbt: Option<&Nbt>) -> Option<i64> {
    match nbt? {
        Nbt::Byte(v) => Some((*v).into()),
        Nbt::Short(v) => Some((*v).into()),
        Nbt::Int(v) => Some((*v).into()),
        Nbt::Long(v) => Some(*v),
        _ => None,
    }
}

/// One stack of its compound.
pub(crate) fn read_stack(table: &ItemTable, c: &NbtCompound) -> Option<ItemStack> {
    let name = c.get("id")?.as_str()?;
    let Some(kind) = table.get(name) else {
        tracing::warn!(item = name, "an unknown item is left out");
        return None;
    };
    // Vanilla leaves a count of 1 out.
    let count = u8::try_from(int(c.get("count")).unwrap_or(1)).ok()?;
    let mut stack = ItemStack::new(kind, count)?;
    if let Some(components) = c.get("components").and_then(Nbt::as_compound) {
        let mut kept = NbtCompound::new();
        for (key, value) in components.iter() {
            if key == DAMAGE {
                stack.damage = u32::try_from(int(Some(value)).unwrap_or(0)).unwrap_or(0);
            } else {
                kept.insert(key, value.clone());
            }
        }
        if kept.iter().next().is_some() {
            let mut bytes = Vec::new();
            kept.encode(&mut bytes);
            stack.components = bytes.into();
        }
    }
    Some(stack)
}

/// The compound of one stack.
pub(crate) fn write_stack(stack: &ItemStack) -> NbtCompound {
    let mut c = NbtCompound::new()
        .with("id", Nbt::String(stack.kind.name.clone()))
        .with("count", Nbt::Int(stack.count.into()));
    let mut input = &*stack.components;
    let mut components = if input.is_empty() {
        NbtCompound::new()
    } else {
        NbtCompound::decode_stored(&mut input).unwrap_or_else(|e| {
            tracing::error!(item = stack.kind.name, "bad item components: {e}");
            NbtCompound::new()
        })
    };
    if stack.damage > 0 {
        let damage = i32::try_from(stack.damage).unwrap_or(i32::MAX);
        components.insert(DAMAGE, Nbt::Int(damage));
    }
    if components.iter().next().is_some() {
        c.insert("components", Nbt::Compound(components));
    }
    c
}

mod comparator;
mod components;
mod cooking;
mod crossbow;
mod held;
mod loot;
mod placed;
mod slots;

use cooking::{read_campfire, read_used, write_cooking};

/// The vanilla format of container block entities.
#[derive(Debug, Clone, Copy, Default)]
pub struct VanillaContainers;

const TIMERS: [&str; 4] = [
    "lit_time_remaining",
    "lit_total_time",
    "cooking_time_spent",
    "cooking_total_time",
];

fn decode(nbt: &[u8]) -> NbtCompound {
    let mut input = nbt;
    if input.is_empty() {
        return NbtCompound::new();
    }
    NbtCompound::decode_stored(&mut input).unwrap_or_else(|e| {
        tracing::error!("bad block entity: {e}");
        NbtCompound::new()
    })
}

impl ContainerFormat for VanillaContainers {
    fn read_stack(&self, table: &ItemTable, mut nbt: &[u8]) -> Option<ItemStack> {
        read_stack(table, &NbtCompound::decode_stored(&mut nbt).ok()?)
    }

    fn check(&self, nbt: &[u8]) -> Result<Vec<u8>, String> {
        let mut input = nbt;
        let mut c = NbtCompound::decode_stored(&mut input)
            .map_err(|e| format!("a block entity's NBT: {e}"))?;
        if !input.is_empty() {
            return Err("bytes follow a block entity's NBT".to_owned());
        }
        if !matches!(c.get("id"), Some(Nbt::String(_))) {
            return Err("a block entity names no type in `id`".to_owned());
        }
        for key in ["x", "y", "z"] {
            c.remove(key);
        }
        let mut out = Vec::new();
        c.encode(&mut out);
        Ok(out)
    }

    fn loaded(&self, components: &[u8]) -> Option<LoadedProjectile> {
        crossbow::loaded(components)
    }

    fn load(&self, components: &[u8], projectile: Option<&LoadedProjectile>) -> Vec<u8> {
        crossbow::load(components, projectile)
    }

    fn check_components(&self, bytes: &[u8]) -> Result<(), String> {
        components::check(bytes)
    }

    fn data_from_text(&self, text: &str) -> Result<Vec<u8>, String> {
        block_data::from_text(text)
    }

    fn with_data(&self, block_entity: &str, data: &[u8]) -> Vec<u8> {
        block_data::block_entity(block_entity, data)
    }

    fn holds_data(&self, block_entity: &[u8], data: &[u8]) -> bool {
        block_data::matches(block_entity, data)
    }

    fn read(&self, table: &ItemTable, nbt: &[u8]) -> ContainerData {
        let c = decode(nbt);
        let [lit, lit_total, cooked, cook_total] =
            TIMERS.map(|k| u16::try_from(int(c.get(k)).unwrap_or(0)).unwrap_or(0));
        ContainerData {
            items: read_slots(table, c.get("Items")),
            furnace: FurnaceTimes {
                lit,
                lit_total,
                cooked,
                cook_total,
            },
            recipes_used: read_used(&c),
            campfire: read_campfire(&c),
        }
    }

    fn write(&self, old: &[u8], block_entity: &str, data: &ContainerData) -> Vec<u8> {
        let mut c = decode(old);
        c.insert("id", Nbt::String(block_entity.to_owned()));
        let items = data.items.iter().map(|(slot, stack)| (*slot, stack));
        c.insert("Items", write_slots(items));
        write_cooking(&mut c, block_entity, data);
        let mut out = Vec::new();
        c.encode(&mut out);
        out
    }

    fn comparator_output(&self, nbt: &[u8]) -> u8 {
        comparator::output(&decode(nbt))
    }

    fn with_comparator_output(&self, old: &[u8], output: u8) -> Vec<u8> {
        comparator::with_output(decode(old), output)
    }

    fn take_loot(&self, nbt: &[u8]) -> Option<(String, i64, Vec<u8>)> {
        loot::take(decode(nbt))
    }

    fn loot_stack(
        &self,
        table: &ItemTable,
        item: &str,
        count: i32,
        components: &str,
    ) -> Option<ItemStack> {
        loot::stack(table, item, count, components)
    }

    fn components_json(&self, stack: &ItemStack) -> String {
        loot::components_json(stack)
    }

    fn to_item(&self, table: &ItemTable, nbt: &[u8]) -> Vec<u8> {
        held::to_item(table, nbt)
    }

    fn picked(&self, table: &ItemTable, nbt: &[u8], keeps: &[(&str, &str)], data: bool) -> Vec<u8> {
        held::picked(table, nbt, keeps, data)
    }

    fn enchant(
        &self,
        table: &ItemTable,
        stack: &ItemStack,
        levels: &[(String, i32)],
    ) -> Option<ItemStack> {
        held::enchant(table, stack, levels)
    }

    fn enchanted(&self, components: &[u8]) -> bool {
        held::enchanted(components)
    }

    fn filled_by_item(
        &self,
        table: &ItemTable,
        old: &[u8],
        block: &PlacedBlock<'_>,
        components: &[u8],
    ) -> Option<Vec<u8>> {
        placed::from_item(table, old, block, components)
    }

    fn kept_state(&self, components: &[u8]) -> Vec<(String, String)> {
        placed::kept_state(components)
    }
}

#[cfg(test)]
mod tests;
