use super::*;
use crate::model::item::{ItemKind, ItemStack, KEPT_CHANCE};

fn table() -> ItemTable {
    ItemTable::new([ItemKind::plain("minecraft:iron_helmet", 1, 1)])
}

fn bytes(entity: &NbtCompound) -> Vec<u8> {
    encode_to_vec(entity)
}

fn decoded(mut bytes: &[u8]) -> NbtCompound {
    NbtCompound::decode_stored(&mut bytes).unwrap_or_default()
}

fn helmet() -> ItemStack {
    ItemStack::new(table().get("iron_helmet").unwrap(), 1).unwrap()
}

#[test]
fn gear_round_trips_and_keeps_the_slots_that_orewyn_does_not_run() {
    let saddle = NbtCompound::new().with("id", Nbt::String("minecraft:saddle".into()));
    let old = NbtCompound::new().with(
        EQUIPMENT,
        Nbt::Compound(NbtCompound::new().with("saddle", Nbt::Compound(saddle.clone()))),
    );
    let mut gear = Gear {
        picks_up: true,
        ..Gear::default()
    };
    gear.items[5] = Some(helmet());
    gear.chances[5] = KEPT_CHANCE;
    let written = write(&bytes(&old), &gear);
    let entity = decoded(&written);
    assert_eq!(read(&table(), &entity), Some(gear.clone()));
    let equipment = entity.get(EQUIPMENT).and_then(Nbt::as_compound).unwrap();
    assert_eq!(equipment.get("saddle"), Some(&Nbt::Compound(saddle)));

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
