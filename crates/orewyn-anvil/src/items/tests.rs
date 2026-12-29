use super::*;
use crate::model::item::{ContainerData, ContainerFormat as _, ItemStack, ItemTable};
use crate::model::item::{FurnaceTimes, ItemKind};
use crate::wire::{Encode, Nbt, NbtCompound};

#[test]
fn a_block_entity_round_trips_and_keeps_unknown_keys() {
    let table = ItemTable::new([ItemKind::plain("minecraft:stick", 1, 64)]);
    let mut stick = ItemStack::new(table.get("stick").unwrap(), 7).unwrap();
    stick.damage = 3;
    let mut kept = NbtCompound::new();
    kept.insert("minecraft:custom_name", Nbt::String("Wand".into()));
    let mut bytes = Vec::new();
    kept.encode(&mut bytes);
    stick.components = bytes.into();
    let mut old = Vec::new();
    NbtCompound::new()
        .with("Lock", Nbt::String("key".into()))
        .encode(&mut old);
    let data = ContainerData {
        items: vec![(4, stick)],
        furnace: FurnaceTimes::default(),
        ..ContainerData::default()
    };
    let format = VanillaContainers;
    let nbt = format.write(&old, "minecraft:chest", &data);
    assert_eq!(format.read(&table, &nbt), data);
    assert_eq!(decode(&nbt).get("Lock"), Some(&Nbt::String("key".into())));
}
