//! What an armour stand wears is saved with it, unless it keeps the slot shut.

use orewyn_shared::world::{PlacedBody, SavedPlaced, Stand};

use super::super::equipment::dress_stand;
use super::super::placed::{read, write};
use crate::wire::{Nbt, NbtCompound, encode_to_vec};

/// The head slot of [`Stand::equipment`].
const HEAD: usize = 5;

fn helmet() -> NbtCompound {
    let mut stack = NbtCompound::new();
    stack.insert("id", Nbt::String("minecraft:iron_helmet".to_owned()));
    stack
}

#[test]
fn a_stand_of_the_running_world_keeps_what_it_wears() {
    let (worn, entity) = dress_stand(&[], HEAD, Some(&helmet()), true).unwrap();
    assert!(entity.is_empty());
    let mut stand = Stand::default();
    stand.equipment[HEAD] = worn.clone();
    let placed = SavedPlaced {
        uuid: [7; 16],
        position: [0.5, 64.0, 0.5].into(),
        rotation: [0.0; 2].into(),
        body: PlacedBody::Stand(Box::new(stand)),
        nbt: Vec::new(),
        values: Vec::new(),
    };
    let mut chunk = NbtCompound::new();
    write(Some(&[placed]), &mut chunk, "a chunk").unwrap();
    let PlacedBody::Stand(read) = read(&mut chunk).unwrap().remove(0).body else {
        panic!("no stand");
    };
    assert_eq!(read.equipment[HEAD], worn);
}

#[test]
fn a_loaded_stand_takes_an_item_into_its_compound_unless_the_slot_is_shut() {
    let mut entity = NbtCompound::new();
    entity.insert("CustomName", Nbt::String("Guard".to_owned()));
    let (_, dressed) = dress_stand(&encode_to_vec(&entity), HEAD, Some(&helmet()), true).unwrap();
    let dressed = NbtCompound::decode_stored(&mut dressed.as_slice()).unwrap();
    assert_eq!(dressed.get("CustomName"), entity.get("CustomName"));
    let equipment = dressed.get("equipment").and_then(Nbt::as_compound).unwrap();
    assert_eq!(equipment.get("head"), Some(&Nbt::Compound(helmet())));

    // Vanilla's bit of the head is the fourth.
    entity.insert("DisabledSlots", Nbt::Int(1 << 4));
    assert!(dress_stand(&encode_to_vec(&entity), HEAD, Some(&helmet()), true).is_none());
}
