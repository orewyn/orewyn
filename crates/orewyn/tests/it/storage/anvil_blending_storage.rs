//! Which stored chunks the storage provider calls old, for new terrain to blend with.
#![allow(missing_docs, clippy::unwrap_used, reason = "a test file")]

use orewyn::model::world_storage::WorldStorage;
use orewyn::storage::anvil::{AnvilStorage, ChunkCodec};
use orewyn::wire::{Nbt, NbtCompound};
use orewyn_shared::world::provider::OldChunks;
use orewyn_shared::world::{Chunk, ChunkPos};

use crate::storage::anvil_storage::{VERSION, codec, overworld, stone_chunk};

/// `chunk` as an upgrade leaves a chunk of an older version, with its `blending_data`.
pub(crate) fn upgraded(codec: &ChunkCodec, chunk: &Chunk) -> Chunk {
    with_sections(codec, chunk, -4, 20)
}

fn with_sections(codec: &ChunkCodec, chunk: &Chunk, min: i32, max: i32) -> Chunk {
    let mut nbt = codec.encode(chunk).unwrap();
    let data = NbtCompound::new()
        .with("min_section", Nbt::Int(min))
        .with("max_section", Nbt::Int(max));
    nbt.insert("blending_data", Nbt::Compound(data));
    codec.decode(&nbt).unwrap()
}

#[test]
fn only_a_chunk_with_blending_data_is_old_also_after_it_is_saved_again() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().to_str().unwrap();
    let storage = AnvilStorage::new(codec(VERSION));
    storage.open("orewyn:world", path, &overworld()).unwrap();
    assert!(
        !storage.may_hold_old_chunks("orewyn:world"),
        "nothing stored"
    );
    let new = stone_chunk(&codec(VERSION), 0, 0);
    let old = upgraded(&codec(VERSION), &stone_chunk(&codec(VERSION), 1, 0));
    storage.save("orewyn:world", &[new, old]).unwrap();
    assert!(storage.may_hold_old_chunks("orewyn:world"));
    let at = |x| storage.old_chunk("orewyn:world", ChunkPos { x, z: 0 });
    assert!(at(0).unwrap().is_none(), "a new chunk");
    assert!(at(2).unwrap().is_none(), "no chunk");
    let found = at(1).unwrap().unwrap();
    assert_eq!((found.min_section, found.max_section), (-4, 20));
    storage.save("orewyn:world", &[found.chunk]).unwrap();
    assert!(at(1).unwrap().is_some(), "saved again");
}

/// A world file can say anything: sections outside the world are an error, not a size to
/// allocate.
#[test]
fn blending_data_outside_the_world_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().to_str().unwrap();
    let storage = AnvilStorage::new(codec(VERSION));
    storage.open("orewyn:world", path, &overworld()).unwrap();
    let bad = [(20, -4), (0, 0), (-4, 1_000_000_000), (i32::MIN, 20)];
    let codec = codec(VERSION);
    let chunks: Vec<Chunk> = (0..)
        .zip(bad)
        .map(|(x, (min, max))| with_sections(&codec, &stone_chunk(&codec, x, 0), min, max))
        .collect();
    storage.save("orewyn:world", &chunks).unwrap();
    for (x, sections) in (0..).zip(bad) {
        let found = storage.old_chunk("orewyn:world", ChunkPos { x, z: 0 });
        assert!(found.is_err(), "sections {sections:?}");
    }
}
