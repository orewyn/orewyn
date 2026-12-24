//! What an item keeps of a block entity, in vanilla's components: `container` for the items
//! and `custom_name` for the name.

use orewyn_model::item::ItemTable;
use orewyn_protocol::{Encode, Nbt, NbtCompound, NbtList};

use super::{decode, int, read_slots, read_stack, write_slots, write_stack};

const CONTAINER: &str = "minecraft:container";
const CUSTOM_NAME: &str = "minecraft:custom_name";

fn encoded(c: &NbtCompound) -> Vec<u8> {
    let mut out = Vec::new();
    c.encode(&mut out);
    out
}

pub(super) fn to_item(table: &ItemTable, nbt: &[u8]) -> Vec<u8> {
    let entity = decode(nbt);
    let mut components = NbtCompound::new();
    if let Some(name) = entity.get("CustomName") {
        components.insert(CUSTOM_NAME, name.clone());
    }
    let slots: Vec<Nbt> = read_slots(table, entity.get("Items"))
        .iter()
        .map(|(slot, stack)| {
            let entry = NbtCompound::new()
                .with("slot", Nbt::Int((*slot).into()))
                .with("item", Nbt::Compound(write_stack(stack)));
            Nbt::Compound(entry)
        })
        .collect();
    if !slots.is_empty() {
        // All entries are compounds, so the list is never mixed.
        let slots = NbtList::new(slots).unwrap_or_default();
        components.insert(CONTAINER, Nbt::List(slots));
    }
    if components.iter().next().is_none() {
        return Vec::new();
    }
    encoded(&components)
}

/// What a block entity holds that is no component: it goes into `block_entity_data`. The
/// position and `keepPacked` belong to the chunk.
const NOT_DATA: [&str; 15] = [
    "id",
    "x",
    "y",
    "z",
    "keepPacked",
    "CustomName",
    "Items",
    "patterns",
    "sherds",
    "profile",
    "custom_name",
    "note_block_sound",
    "bees",
    "item",
    "components",
];

pub(super) fn picked(table: &ItemTable, nbt: &[u8], keeps: &[(&str, &str)], data: bool) -> Vec<u8> {
    let entity = decode(nbt);
    let banner = entity.get("id").and_then(Nbt::as_str) == Some("minecraft:banner");
    let mut components = if data {
        decode(&to_item(table, nbt))
    } else {
        NbtCompound::new()
    };
    // Vanilla gives the looks of a banner and a decorated pot also without the data.
    copy(
        &entity,
        &mut components,
        "patterns",
        "minecraft:banner_patterns",
    );
    copy(
        &entity,
        &mut components,
        "sherds",
        "minecraft:pot_decorations",
    );
    if banner {
        copy(&entity, &mut components, "CustomName", CUSTOM_NAME);
    }
    if data {
        add_data(&entity, &mut components);
    }
    if !keeps.is_empty() {
        let mut state = NbtCompound::new();
        for (property, value) in keeps {
            state.insert(*property, Nbt::String((*value).to_owned()));
        }
        components.insert("minecraft:block_state", Nbt::Compound(state));
    }
    if components.iter().next().is_none() {
        return Vec::new();
    }
    encoded(&components)
}

fn copy(entity: &NbtCompound, components: &mut NbtCompound, key: &str, component: &str) {
    if let Some(value) = entity.get(key) {
        components.insert(component, value.clone());
    }
}

/// The rest of what a block entity holds, as components and as `block_entity_data`.
fn add_data(entity: &NbtCompound, components: &mut NbtCompound) {
    // What vanilla keeps beside the block entity's own keys, such as from a placed item.
    if let Some(kept) = entity.get("components").and_then(Nbt::as_compound) {
        for (key, value) in kept.iter() {
            components.insert(key, value.clone());
        }
    }
    copy(entity, components, "profile", "minecraft:profile");
    copy(entity, components, "custom_name", CUSTOM_NAME);
    copy(
        entity,
        components,
        "note_block_sound",
        "minecraft:note_block_sound",
    );
    copy(entity, components, "bees", "minecraft:bees");
    // The one stack of a decorated pot.
    if let Some(item) = entity.get("item") {
        let slot = NbtCompound::new()
            .with("slot", Nbt::Int(0))
            .with("item", item.clone());
        let slots = NbtList::new(vec![Nbt::Compound(slot)]).unwrap_or_default();
        components.insert(CONTAINER, Nbt::List(slots));
    }
    let mut rest = NbtCompound::new();
    for (key, value) in entity.iter() {
        if !NOT_DATA.contains(&key) {
            rest.insert(key, value.clone());
        }
    }
    let id = entity.get("id").and_then(Nbt::as_str);
    let has_rest = rest.iter().next().is_some();
    if let Some(id) = id.filter(|_| has_rest) {
        rest.insert("id", Nbt::String(id.to_owned()));
        components.insert("minecraft:block_entity_data", Nbt::Compound(rest));
    }
}

pub(super) fn enchanted(components: &[u8]) -> bool {
    let components = decode(components);
    let levels = components
        .get("minecraft:enchantments")
        .and_then(Nbt::as_compound);
    levels.is_some_and(|l| l.iter().next().is_some())
}

pub(super) fn from_item(
    table: &ItemTable,
    old: &[u8],
    block_entity: &str,
    size: u8,
    components: &[u8],
) -> Option<Vec<u8>> {
    let components = decode(components);
    let name = components.get(CUSTOM_NAME);
    let items: Vec<_> = match components.get(CONTAINER) {
        Some(Nbt::List(slots)) => slots
            .items()
            .iter()
            .filter_map(Nbt::as_compound)
            .filter_map(|entry| {
                let slot = u8::try_from(int(entry.get("slot"))?).ok()?;
                let stack = read_stack(table, entry.get("item")?.as_compound()?)?;
                (slot < size).then_some((slot, stack))
            })
            .collect(),
        _ => Vec::new(),
    };
    if name.is_none() && items.is_empty() {
        return None;
    }
    let mut entity = decode(old);
    entity.insert("id", Nbt::String(block_entity.to_owned()));
    if let Some(name) = name {
        entity.insert("CustomName", name.clone());
    }
    let items = items.iter().map(|(slot, stack)| (*slot, stack));
    entity.insert("Items", write_slots(items));
    Some(encoded(&entity))
}

#[cfg(test)]
mod tests {
    use super::*;
    use orewyn_model::item::{ItemKind, ItemStack};

    #[test]
    fn what_a_broken_box_keeps_fills_a_placed_one() {
        let table = ItemTable::new([ItemKind::plain("minecraft:stick", 1, 64)]);
        let stick = ItemStack::new(table.get("stick").unwrap(), 7).unwrap();
        let entity = NbtCompound::new()
            .with("Items", write_slots([(4, &stick)].into_iter()))
            .with("CustomName", Nbt::String("Loot".into()));
        let item = to_item(&table, &encoded(&entity));
        let placed = from_item(&table, &[], "minecraft:shulker_box", 27, &item).unwrap();
        let placed = decode(&placed);
        assert_eq!(read_slots(&table, placed.get("Items")), [(4, stick)]);
        assert_eq!(placed.get("CustomName"), entity.get("CustomName"));
        // A slot that the block does not have is left out.
        let cut = from_item(&table, &[], "minecraft:hopper", 4, &item).unwrap();
        assert!(read_slots(&table, decode(&cut).get("Items")).is_empty());
    }

    #[test]
    fn a_plain_item_and_an_empty_box_keep_nothing() {
        let table = ItemTable::default();
        assert!(to_item(&table, &[]).is_empty());
        assert_eq!(from_item(&table, &[], "minecraft:barrel", 27, &[]), None);
    }
}
