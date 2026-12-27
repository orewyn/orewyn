use uuid::Uuid;

use super::VanillaContainers;
use crate::model::item::ItemTable;
use crate::model::{DisplayFormat as _, MetadataValue};
use crate::wire::{Nbt, NbtCompound, NbtList, encode_to_vec};

fn shown(kind: &str, nbt: &NbtCompound) -> Vec<(u8, MetadataValue)> {
    let items = ItemTable::default();
    VanillaContainers.display(&items, None, kind, &encode_to_vec(nbt))
}

#[test]
fn what_is_missing_or_has_another_form_keeps_the_default() {
    let short = NbtList::new(vec![Nbt::Float(1.0)]).unwrap();
    let turn = NbtCompound::new().with("scale", Nbt::List(short));
    let odd = NbtCompound::new()
        .with("transformation", Nbt::Compound(turn))
        .with("billboard", Nbt::String("sideways".into()))
        .with("view_range", Nbt::Float(f32::NAN))
        .with("block_state", Nbt::String("minecraft:stone".into()))
        .with("item", Nbt::String("minecraft:stone".into()));
    assert_eq!(shown("block_display", &odd), []);
    assert_eq!(shown("item_display", &odd), []);
    assert_eq!(shown("pig", &odd), []);
}

#[test]
fn a_click_replaces_the_one_before_and_keeps_the_other_keys() {
    let start = NbtCompound::new().with("width", Nbt::Float(2.0));
    let once = VanillaContainers.clicked(&encode_to_vec(&start), true, Uuid::from_u128(1), 5);
    let twice = VanillaContainers.clicked(&once, true, Uuid::from_u128(2), 9);
    let c = super::super::super::decode(&twice);
    let attack = c.get("attack").and_then(Nbt::as_compound).unwrap();
    assert_eq!(attack.get("timestamp"), Some(&Nbt::Long(9)));
    assert_eq!(attack.get("player"), Some(&Nbt::IntArray(vec![0, 0, 0, 2])));
    assert_eq!(c.get("width"), Some(&Nbt::Float(2.0)));
    assert!(c.get("interaction").is_none());
}
