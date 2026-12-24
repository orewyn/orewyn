use crate::model::item::{ItemKind, ItemStack};

use super::super::held::{picked, to_item};
use super::super::read_slots;
use super::*;

const fn block(block_entity: &str, slots: u8) -> PlacedBlock<'_> {
    PlacedBlock {
        block_entity,
        slots,
        data: true,
    }
}

#[test]
fn what_a_broken_box_keeps_fills_a_placed_one() {
    let table = ItemTable::new([ItemKind::plain("minecraft:stick", 1, 64)]);
    let stick = ItemStack::new(table.get("stick").unwrap(), 7).unwrap();
    let entity = NbtCompound::new()
        .with("Items", write_slots([(4, &stick)].into_iter()))
        .with("CustomName", Nbt::String("Loot".into()));
    let item = to_item(&table, &encoded(&entity));
    let shulker = block("minecraft:shulker_box", 27);
    let placed = from_item(&table, &[], &shulker, &item).unwrap();
    let placed = decode(&placed);
    assert_eq!(read_slots(&table, placed.get("Items")), [(4, stick)]);
    assert_eq!(placed.get("CustomName"), entity.get("CustomName"));
    // A slot that the block does not have is left out.
    let cut = from_item(&table, &[], &block("minecraft:hopper", 4), &item).unwrap();
    assert!(read_slots(&table, decode(&cut).get("Items")).is_empty());
}

#[test]
fn a_plain_item_and_an_empty_box_keep_nothing() {
    let table = ItemTable::default();
    assert!(to_item(&table, &[]).is_empty());
    let barrel = block("minecraft:barrel", 27);
    assert_eq!(from_item(&table, &[], &barrel, &[]), None);
}

#[test]
fn a_picked_block_entity_comes_back_when_placed() {
    let table = ItemTable::default();
    let text = |s: &str| Nbt::String(s.into());
    let skull = NbtCompound::new()
        .with("id", text("minecraft:skull"))
        .with("profile", text("Ann"))
        .with("custom_name", text("Head"))
        .with("note_block_sound", text("minecraft:ambient.cave"))
        .with("extra", Nbt::Int(3));
    let item = picked(&table, &encoded(&skull), &[], true);
    let placed = from_item(&table, &[], &block("minecraft:skull", 0), &item).unwrap();
    let placed = decode(&placed);
    for (key, value) in skull.iter() {
        assert_eq!(placed.get(key), Some(value), "{key}");
    }
    // The data is for its own type, and only for a player who may apply it.
    let other = from_item(&table, &[], &block("minecraft:sign", 0), &item).unwrap();
    assert_eq!(decode(&other).get("extra"), None);
    let denied = PlacedBlock {
        data: false,
        ..block("minecraft:skull", 0)
    };
    let denied = from_item(&table, &[], &denied, &item).unwrap();
    assert_eq!(decode(&denied).get("extra"), None);
}

#[test]
fn a_pot_takes_its_stack_and_a_hive_its_honey() {
    let table = ItemTable::new([ItemKind::plain("minecraft:stick", 1, 64)]);
    let stick = ItemStack::new(table.get("stick").unwrap(), 1).unwrap();
    let stack = Nbt::Compound(super::super::write_stack(&stick));
    let pot = NbtCompound::new()
        .with("id", Nbt::String("minecraft:decorated_pot".into()))
        .with("item", stack.clone());
    let item = picked(&table, &encoded(&pot), &[("honey_level", "3")], true);
    let placed = from_item(&table, &[], &block("minecraft:decorated_pot", 0), &item).unwrap();
    assert_eq!(decode(&placed).get("item"), Some(&stack));
    assert_eq!(kept_state(&item), [("honey_level".into(), "3".into())]);
}
