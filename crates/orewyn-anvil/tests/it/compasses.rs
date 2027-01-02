//! The lodestone compass in a container is saved with vanilla's name of its dimension.

use std::collections::BTreeMap;

use crate::helpers::{VERSION, codec, overworld, stone_chunk};
use orewyn_anvil::AnvilStorage;
use orewyn_model::model::world_storage::WorldStorage;
use orewyn_model::wire::{Nbt, NbtCompound, NbtList, encode_to_vec};
use orewyn_shared::world::{BlockEntity, BlockPos, Chunk, ChunkPos};

/// A chest with a box that holds a compass, which points into `dimension`.
fn chest(dimension: &str) -> BlockEntity {
    let list = |item| Nbt::List(NbtList::new(vec![Nbt::Compound(item)]).unwrap());
    let target = NbtCompound::new().with("dimension", Nbt::String(dimension.to_owned()));
    let tracker = NbtCompound::new().with("target", Nbt::Compound(target));
    let components = NbtCompound::new().with("minecraft:lodestone_tracker", Nbt::Compound(tracker));
    let compass = NbtCompound::new().with("components", Nbt::Compound(components));
    let components = NbtCompound::new().with("minecraft:container", list(compass));
    let boxed = NbtCompound::new().with("components", Nbt::Compound(components));
    let nbt = NbtCompound::new()
        .with("id", Nbt::String("minecraft:chest".to_owned()))
        .with("Items", list(boxed));
    BlockEntity {
        pos: BlockPos { x: 1, y: -64, z: 2 },
        nbt: encode_to_vec(&nbt),
    }
}

fn load(storage: &AnvilStorage, world: &str) -> Chunk {
    let mut chunks = storage.load(world, &[ChunkPos { x: 0, z: 0 }]).unwrap();
    chunks.remove(0).unwrap()
}

#[test]
fn a_compass_in_a_chest_names_the_dimension_on_disk_and_the_world_in_memory() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().to_str().unwrap();
    let storage = AnvilStorage::new(codec(VERSION));
    storage.open("orewyn:world", path, &overworld()).unwrap();
    let mut chunk = stone_chunk(&codec(VERSION), 0, 0);
    let held = chest("orewyn:world");
    chunk.block_entities = BTreeMap::from([(held.pos, held.clone())]).into();
    storage.save("orewyn:world", &[chunk]).unwrap();
    let read = load(&storage, "orewyn:world");
    assert_eq!(read.block_entities.get(&held.pos), Some(&held));
    storage.close("orewyn:world").unwrap();

    // A save that another world ID opens reads the dimension that the file names.
    storage.open("orewyn:renamed", path, &overworld()).unwrap();
    let read = load(&storage, "orewyn:renamed");
    let renamed = chest("orewyn:renamed");
    assert_eq!(read.block_entities.get(&held.pos), Some(&renamed));
}
