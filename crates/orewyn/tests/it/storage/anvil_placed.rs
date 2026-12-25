//! The armour stands, item frames and paintings of an entity file: taken out of the list as
//! their chunk loads, and written back as they were.
#![allow(missing_docs, clippy::unwrap_used, reason = "a test file")]

use orewyn::protocol::Encode;
use orewyn::wire::{Nbt, NbtCompound, NbtList};
use orewyn_shared::world::provider::WorldStorage;
use orewyn_shared::world::{ChunkPos, Frame, PlacedBody, SavedPlaced, Stand};

use crate::storage::anvil_entities::{HERE, entry, load_and_save, open, stored, world};
use crate::storage::anvil_storage::VERSION;

fn list(items: Vec<Nbt>) -> Nbt {
    Nbt::List(NbtList::new(items).unwrap())
}

fn entity(id: &str, n: i32) -> NbtCompound {
    let pos = [0.5, 70.0, 0.5].map(Nbt::Double);
    NbtCompound::new()
        .with("id", Nbt::String(id.into()))
        .with("Pos", list(pos.to_vec()))
        .with("UUID", Nbt::IntArray(vec![0, 0, 0, n]))
        .with("mod:field", Nbt::String("kept".into()))
}

fn stack(name: &str) -> Nbt {
    Nbt::Compound(
        NbtCompound::new()
            .with("id", Nbt::String(name.into()))
            .with("count", Nbt::Int(1)),
    )
}

fn placed() -> Vec<Nbt> {
    let turned = list([1.0, 2.0, 3.0].map(Nbt::Float).to_vec());
    let stand = entity("minecraft:armor_stand", 1)
        .with("ShowArms", Nbt::Byte(1))
        .with(
            "Pose",
            Nbt::Compound(NbtCompound::new().with("Head", turned)),
        )
        .with(
            "equipment",
            Nbt::Compound(NbtCompound::new().with("head", stack("minecraft:stone"))),
        );
    let block = Nbt::IntArray(vec![0, 70, 0]);
    let frame = entity("minecraft:glow_item_frame", 2)
        .with("block_pos", block.clone())
        .with("Facing", Nbt::Byte(5))
        .with("Item", stack("minecraft:stick"))
        .with("ItemRotation", Nbt::Byte(3));
    let painting = entity("minecraft:painting", 3)
        .with("block_pos", block)
        .with("facing", Nbt::Byte(1))
        .with("variant", Nbt::String("minecraft:kebab".into()));
    [stand, frame, painting].map(Nbt::Compound).to_vec()
}

#[test]
fn placed_entities_load_with_their_chunk_and_are_saved_as_they_were() {
    let mut all = placed();
    let pig = Nbt::Compound(entity("minecraft:pig", 4));
    all.push(pig);
    let dir = world(&entry(VERSION, NbtCompound::new()).with("Entities", list(all.clone())));
    let chunk = open(dir.path())
        .load(
            "orewyn:world",
            &[ChunkPos {
                x: HERE.x,
                z: HERE.z,
            }],
        )
        .map(|mut c| c.remove(0).unwrap());
    let found = chunk.unwrap().placed.unwrap();
    let [stand, frame, painting] = &*found else {
        panic!("{found:?}");
    };
    let PlacedBody::Stand(s) = &stand.body else {
        panic!("{stand:?}");
    };
    assert!(s.flags == Stand::ARMS && !s.equipment[5].is_empty());
    assert_eq!(s.pose[0], Some([1.0, 2.0, 3.0]));
    let PlacedBody::Frame(f) = &frame.body else {
        panic!("{frame:?}");
    };
    assert_eq!((f.glowing, f.facing, f.turn), (true, 5, 3));
    // The painting's 1 is west, which is face 4.
    assert!(
        matches!(&painting.body, PlacedBody::Painting { facing: 4, .. }),
        "{painting:?}"
    );

    load_and_save(dir.path());
    let saved = stored(dir.path()).unwrap();
    let Some(Nbt::List(saved)) = saved.get("Entities") else {
        panic!("{saved:?}");
    };
    assert_eq!(saved.items().len(), all.len());
    for item in &all {
        assert!(saved.items().contains(item), "{item:?} is gone");
    }
}

/// A frame that generation hung has no saved NBT, and its stack is saved all the same.
#[test]
fn the_stack_of_a_frame_that_generation_hung_is_saved() {
    let dir = world(&entry(VERSION, entity("minecraft:pig", 1)));
    let storage = open(dir.path());
    let mut chunk = storage
        .load("orewyn:world", &[HERE])
        .unwrap()
        .remove(0)
        .unwrap();
    let mut item = Vec::new();
    let Nbt::Compound(elytra) = stack("minecraft:elytra") else {
        panic!("a compound");
    };
    elytra.encode(&mut item);
    chunk.placed = Some(vec![SavedPlaced {
        uuid: [1; 16],
        position: [0.03125, 70.5, 0.5],
        rotation: [270.0, 0.0],
        body: PlacedBody::Frame(Frame {
            block: [0, 70, 0],
            facing: 5,
            item: item.clone(),
            ..Frame::default()
        }),
        nbt: Vec::new(),
        values: Vec::new(),
    }]);
    storage.save("orewyn:world", &[chunk]).unwrap();
    let again = open(dir.path())
        .load("orewyn:world", &[HERE])
        .unwrap()
        .remove(0);
    let found = again.unwrap().placed.unwrap();
    let [PlacedBody::Frame(frame)] = [&found[0].body] else {
        panic!("{found:?}");
    };
    assert_eq!(frame.item, item);
}
