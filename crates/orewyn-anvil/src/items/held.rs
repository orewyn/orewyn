//! What an item keeps of a block entity, in vanilla's components: `container` for the items
//! and `custom_name` for the name.

use std::sync::Arc;

use crate::model::item::{ItemStack, ItemTable};
use crate::tag::{bytes_or_none, list};
use crate::wire::{Nbt, NbtCompound, encode_to_vec};

use super::{decode, int, read_slots};

pub(super) const CONTAINER: &str = "minecraft:container";
pub(super) const CUSTOM_NAME: &str = "minecraft:custom_name";

/// Whether these components name a map, which is all that a cartography table asks.
pub(super) fn mapped(components: &[u8]) -> bool {
    decode(components).get("minecraft:map_id").is_some()
}

pub(super) fn pages(components: &[u8]) -> usize {
    let c = decode(components);
    let book = c
        .get("minecraft:written_book_content")
        .or_else(|| c.get("minecraft:writable_book_content"));
    match book {
        Some(Nbt::Compound(book)) => match book.get("pages") {
            Some(Nbt::List(pages)) => pages.items().len(),
            _ => 0,
        },
        _ => 0,
    }
}

/// The stack of a saved or signed book.
pub(super) fn edit_book(
    table: &ItemTable,
    book: &ItemStack,
    pages: &[String],
    signed: Option<(&str, &str)>,
) -> Option<ItemStack> {
    let text = |t: &str| NbtCompound::new().with("raw", Nbt::String(t.to_owned()));
    let pages: Vec<Nbt> = pages.iter().map(|p| Nbt::Compound(text(p))).collect();
    let mut content = NbtCompound::new();
    if !pages.is_empty() {
        content.insert("pages", list(pages));
    }
    let mut edited = book.clone();
    let mut components = decode(&book.components);
    if let Some((title, author)) = signed {
        content.insert("title", Nbt::Compound(text(title)));
        content.insert("author", Nbt::String(author.to_owned()));
        content.insert("resolved", Nbt::Byte(1));
        edited.kind = Arc::clone(table.get("minecraft:written_book")?);
        components.remove("minecraft:writable_book_content");
        components.insert("minecraft:written_book_content", Nbt::Compound(content));
    } else {
        components.insert("minecraft:writable_book_content", Nbt::Compound(content));
    }
    edited.components = encode_to_vec(&components).into();
    Some(edited)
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
                .with("item", Nbt::Compound(stack.to_nbt()));
            Nbt::Compound(entry)
        })
        .collect();
    if !slots.is_empty() {
        components.insert(CONTAINER, list(slots));
    }
    bytes_or_none(&components)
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
    bytes_or_none(&components)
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
        components.insert(CONTAINER, list(vec![Nbt::Compound(slot)]));
    }
    // By key, so that equal data makes equal items, whatever wrote the block entity first.
    let mut data: Vec<_> = entity.iter().filter(|e| !NOT_DATA.contains(&e.0)).collect();
    data.sort_unstable_by_key(|e| e.0);
    let mut rest = NbtCompound::new();
    for (key, value) in data {
        rest.insert(key, value.clone());
    }
    let id = entity.get("id").and_then(Nbt::as_str);
    let has_rest = !rest.is_empty();
    if let Some(id) = id.filter(|_| has_rest) {
        rest.insert("id", Nbt::String(id.to_owned()));
        components.insert("minecraft:block_entity_data", Nbt::Compound(rest));
    }
}

pub(super) fn enchantments(components: &[u8]) -> Vec<(String, i32)> {
    let components = decode(components);
    let levels = components
        .get("minecraft:enchantments")
        .and_then(Nbt::as_compound);
    let levels = levels.into_iter().flat_map(NbtCompound::iter);
    levels
        .filter_map(|(id, level)| Some((id.to_owned(), i32::try_from(int(Some(level))?).ok()?)))
        .collect()
}

pub(super) fn enchanted(components: &[u8]) -> bool {
    !enchantments(components).is_empty()
}

/// Adds each of `levels`, keeping the higher level.
pub(super) fn enchant(
    table: &ItemTable,
    stack: &ItemStack,
    levels: &[(String, i32)],
) -> Option<ItemStack> {
    let mut enchanted = stack.clone();
    let mut component = "minecraft:enchantments";
    if &*stack.kind.name == "minecraft:book" {
        enchanted.kind = Arc::clone(table.get("minecraft:enchanted_book")?);
        component = "minecraft:stored_enchantments";
    }
    let mut components = decode(&stack.components);
    let old = components.get(component).and_then(Nbt::as_compound);
    let mut map = old.cloned().unwrap_or_default();
    for (id, level) in levels {
        let level = int(map.get(id)).unwrap_or(0).max(i64::from(*level));
        map.insert(
            id.as_str(),
            Nbt::Int(i32::try_from(level).unwrap_or(255).min(255)),
        );
    }
    components.insert(component, Nbt::Compound(map));
    enchanted.components = encode_to_vec(&components).into();
    Some(enchanted)
}
