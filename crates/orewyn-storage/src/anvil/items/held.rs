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
