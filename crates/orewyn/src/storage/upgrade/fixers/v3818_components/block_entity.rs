//! `BlockEntityTag`: the entries with a component of their own leave it.

use crate::protocol::{Nbt, NbtCompound};

use crate::storage::upgrade::block_entities::util::{
    compound, dye_name, ensure_namespaced, int_at, list, list_at, str_at, text_tag,
};

use super::Stack;

/// The block entities whose `Items` become `minecraft:container`.
const CONTAINERS: &[&str] = &[
    "minecraft:shulker_box",
    "minecraft:chest",
    "minecraft:trapped_chest",
    "minecraft:furnace",
    "minecraft:ender_chest",
    "minecraft:dispenser",
    "minecraft:dropper",
    "minecraft:brewing_stand",
    "minecraft:hopper",
    "minecraft:barrel",
    "minecraft:smoker",
    "minecraft:blast_furnace",
    "minecraft:campfire",
    "minecraft:chiseled_bookshelf",
    "minecraft:crafter",
];

pub(super) fn fix(stack: &mut Stack, tag: &mut NbtCompound) {
    let id = ensure_namespaced(str_at(tag, "id").unwrap_or(""));
    if let Some(lock) = tag.remove("Lock") {
        stack.set("minecraft:lock", lock);
    }
    loot(stack, tag);
    match id.as_str() {
        "minecraft:skull" => move_to(stack, tag, "note_block_sound", "minecraft:note_block_sound"),
        "minecraft:decorated_pot" => pot(stack, tag),
        "minecraft:banner" => banner(stack, tag),
        "minecraft:beehive" => move_to(stack, tag, "bees", "minecraft:bees"),
        other if CONTAINERS.contains(&other) => container(stack, tag),
        _ => {}
    }
    // With nothing but the `id` left, the tag goes.
    if tag.iter().all(|(key, _)| key == "id") {
        tag.remove("id");
    }
}

fn move_to(stack: &mut Stack, tag: &mut NbtCompound, key: &str, component: &str) {
    if let Some(value) = tag.remove(key) {
        stack.set(component, value);
    }
}

fn loot(stack: &mut Stack, tag: &mut NbtCompound) {
    let Some(table) = tag.remove("LootTable") else {
        return;
    };
    let mut loot = NbtCompound::new().with("loot_table", table);
    if let Some(seed) = tag
        .remove("LootTableSeed")
        .as_ref()
        .and_then(crate::storage::upgrade::block_entities::util::number)
        && seed != 0
    {
        loot.insert("seed", Nbt::Long(seed));
    }
    stack.set("minecraft:container_loot", Nbt::Compound(loot));
}

fn pot(stack: &mut Stack, tag: &mut NbtCompound) {
    move_to(stack, tag, "sherds", "minecraft:pot_decorations");
    if let Some(item) = tag.remove("item") {
        let slot = compound([("slot", Nbt::Int(0)), ("item", item)]);
        stack.set("minecraft:container", list(vec![slot]));
    }
}

fn banner(stack: &mut Stack, tag: &mut NbtCompound) {
    move_to(stack, tag, "patterns", "minecraft:banner_patterns");
    if let Some(base) = int_at(tag, "Base") {
        stack.set("minecraft:base_color", text_tag(dye_name(base)));
    }
    tag.remove("Base");
}

fn container(stack: &mut Stack, tag: &mut NbtCompound) {
    let slots: Vec<Nbt> = list_at(tag, "Items")
        .unwrap_or_default()
        .iter()
        .filter_map(Nbt::as_compound)
        .map(|item| {
            let mut item = item.clone();
            let slot = int_at(&item, "Slot").unwrap_or(0) & 0xff;
            item.remove("Slot");
            compound([("slot", Nbt::Int(slot)), ("item", Nbt::Compound(item))])
        })
        .collect();
    if !slots.is_empty() {
        stack.set("minecraft:container", list(slots));
    }
    tag.remove("Items");
}
