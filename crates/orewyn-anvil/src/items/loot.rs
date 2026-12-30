//! The loot of a container: `LootTable` and `LootTableSeed` of its block entity, the
//! stacks that a table gives, in NBT, and what a broken block keeps of its block entity.

use crate::model::item::{ItemStack, ItemTable, KeptFormat};
use crate::tag::bytes_or_none;
use crate::wire::{Nbt, NbtCompound, encode_to_vec};
use serde_json::Value;

use super::{VanillaContainers, decode, held, int, read_stack};
use orewyn_storage::json::{from_json, to_json};

impl KeptFormat for VanillaContainers {
    fn changed_stack(
        &self,
        table: &ItemTable,
        original: &ItemStack,
        item: &str,
        count: i32,
        components: &str,
    ) -> Option<ItemStack> {
        changed(table, original, item, count, components)
    }

    fn entity_components(&self, table: &ItemTable, nbt: &[u8]) -> (Vec<u8>, String) {
        let components = held::picked(table, nbt, &[], true);
        let json = to_json(&Nbt::Compound(decode(&components))).to_string();
        (components, json)
    }

    fn keep_exact(&self, rolled: &[u8], kept: &[u8]) -> Vec<u8> {
        let (mut out, kept) = (decode(rolled), decode(kept));
        for (key, value) in kept.iter() {
            if out.get(key).is_some() {
                out.insert(key, value.clone());
            }
        }
        bytes_or_none(&out)
    }
}

/// The loot table that a block entity has still to be filled from.
pub(super) fn table(c: &NbtCompound) -> Option<&str> {
    c.get("LootTable")?.as_str()
}

/// The loot table and seed of a block entity, and the block entity without them.
pub(super) fn take(mut c: NbtCompound) -> Option<(String, i64, Vec<u8>)> {
    let table = table(&c)?.to_owned();
    let seed = int(c.get("LootTableSeed")).unwrap_or(0);
    c.remove("LootTable");
    c.remove("LootTableSeed");
    Some((table, seed, encode_to_vec(&c)))
}

/// The changed components of a stack, as JSON.
pub(super) fn components_json(stack: &ItemStack) -> String {
    let c = stack.to_nbt();
    let components = c.get("components").map(to_json);
    components.map_or_else(|| "{}".to_owned(), |v| v.to_string())
}

/// A JSON object of components as NBT.
pub(super) fn json_components(json: &str) -> Option<NbtCompound> {
    let components: Value = serde_json::from_str(json).ok()?;
    match from_json(&components)? {
        Nbt::Compound(components) => Some(components),
        _ => None,
    }
}

/// The stack of one result of a loot table.
pub(super) fn stack(
    table: &ItemTable,
    item: &str,
    count: i32,
    components: &str,
) -> Option<ItemStack> {
    let components: Value = serde_json::from_str(components).ok()?;
    let mut c = NbtCompound::new()
        .with("id", Nbt::String(item.to_owned()))
        .with("count", Nbt::Int(count));
    if let Some(components) = from_json(&components) {
        c.insert("components", components);
    }
    read_stack(table, &c)
}

/// `original` as an item modifier left it. A component that reads as before keeps its NBT.
pub(super) fn changed(
    table: &ItemTable,
    original: &ItemStack,
    item: &str,
    count: i32,
    components: &str,
) -> Option<ItemStack> {
    if count <= 0 || item == "minecraft:air" {
        return None;
    }
    let components: serde_json::Map<String, Value> = serde_json::from_str(components).ok()?;
    let old = original.to_nbt();
    let old = old.get("components").and_then(Nbt::as_compound);
    let mut kept = NbtCompound::new();
    for (key, value) in &components {
        let same = old
            .and_then(|old| old.get(key))
            .filter(|was| to_json(was) == *value);
        if let Some(nbt) = same.cloned().or_else(|| from_json(value)) {
            kept.insert(key.as_str(), nbt);
        }
    }
    let count = count.min(i32::from(u8::MAX));
    let mut c = NbtCompound::new()
        .with("id", Nbt::String(item.to_owned()))
        .with("count", Nbt::Int(count));
    if !components.is_empty() {
        c.insert("components", Nbt::Compound(kept));
    }
    read_stack(table, &c)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::item::ItemKind;

    #[test]
    fn a_rolled_stack_keeps_its_damage_and_components() {
        let mut sword = ItemKind::plain("minecraft:iron_sword", 1, 1);
        sword.max_damage = 250;
        let table = ItemTable::new([sword]);
        let components = r#"{"minecraft:damage":7,"minecraft:repair_cost":1}"#;
        let got = stack(&table, "minecraft:iron_sword", 1, components).unwrap();
        assert_eq!((got.count, got.damage), (1, 7));
        assert!(!got.components.is_empty());
    }

    #[test]
    fn a_tool_reads_back_its_enchantments() {
        let table = ItemTable::new([ItemKind::plain("minecraft:shears", 1, 1)]);
        let components = r#"{"minecraft:enchantments":{"minecraft:silk_touch":1}}"#;
        let got = stack(&table, "minecraft:shears", 1, components).unwrap();
        assert_eq!(components_json(&got), components);
    }

    #[test]
    fn the_loot_keys_are_taken_once() {
        let chest = NbtCompound::new()
            .with("LootTable", Nbt::String("minecraft:chests/x".into()))
            .with("LootTableSeed", Nbt::Long(-3));
        let (table, seed, rest) = take(chest).unwrap();
        assert_eq!((table.as_str(), seed), ("minecraft:chests/x", -3));
        assert_eq!(take(decode(&rest)), None);
    }
}
