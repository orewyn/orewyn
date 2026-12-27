use super::*;
use crate::model::item::{ItemKind, ItemStack, KEPT_CHANCE};

fn table() -> ItemTable {
    ItemTable::new([ItemKind::plain("minecraft:iron_helmet", 1, 1)])
}

fn decoded(mut bytes: &[u8]) -> NbtCompound {
    NbtCompound::decode_stored(&mut bytes).unwrap_or_default()
}

fn helmet() -> ItemStack {
    ItemStack::new(table().get("iron_helmet").unwrap(), 1).unwrap()
}

#[test]
fn gear_round_trips_with_the_body_and_the_saddle() {
    let mut gear = Gear {
        picks_up: true,
        ..Gear::default()
    };
    for index in [5, 6, 7] {
        gear.items[index] = Some(helmet());
        gear.chances[index] = KEPT_CHANCE;
    }
    let written = write(&[], &gear);
    let entity = decoded(&written);
    assert_eq!(read(&table(), &entity), Some(gear.clone()));
    let equipment = entity.get(EQUIPMENT).and_then(Nbt::as_compound).unwrap();
    assert!(equipment.get("body").is_some() && equipment.get("saddle").is_some());

    gear.items[5] = None;
    let entity = decoded(&write(&written, &gear));
    let equipment = entity.get(EQUIPMENT).and_then(Nbt::as_compound).unwrap();
    assert!(equipment.get("head").is_none());
}

#[test]
fn nothing_is_written_for_gear_that_holds_nothing() {
    assert!(write(&[], &Gear::default()).is_empty());
}

#[test]
fn an_unknown_item_is_left_as_it_is() {
    let unknown = NbtCompound::new().with("id", Nbt::String("mod:gizmo".into()));
    let equipment = NbtCompound::new().with("head", Nbt::Compound(unknown));
    let entity = NbtCompound::new().with(EQUIPMENT, Nbt::Compound(equipment));
    assert_eq!(read(&table(), &entity), None);
}
