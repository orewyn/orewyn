//! How often a save waits for the disk.

use std::collections::BTreeMap;

use orewyn_shared::world::Chunk;
use orewyn_storage::trace::{Step, take};

use super::{WORLD, chunk, open};
use crate::model::world_storage::WorldStorage;
use crate::wire::{Nbt, NbtCompound, NbtList, encode_to_vec};
use crate::{ENTITIES_KEY, POI_KEY};

fn list(item: NbtCompound) -> Nbt {
    Nbt::List(NbtList::new(vec![Nbt::Compound(item)]).unwrap())
}

/// A chunk with an entity and a point of interest of a mod, which the blocks do not say.
fn with_mob_and_point(x: i32, z: i32) -> Chunk {
    let mut entity = NbtCompound::new();
    entity.insert("id", Nbt::String("minecraft:pig".into()));
    let mut record = NbtCompound::new();
    record.insert("pos", Nbt::IntArray(vec![x * 16, 0, z * 16]));
    record.insert("type", Nbt::String("mod:point".into()));
    record.insert("free_tickets", Nbt::Int(0));
    let mut section = NbtCompound::new();
    section.insert("Valid", Nbt::Byte(1));
    section.insert("Records", list(record));
    let mut sections = NbtCompound::new();
    sections.insert("0", Nbt::Compound(section));
    let mut opaque = NbtCompound::new();
    opaque.insert(ENTITIES_KEY, list(entity));
    opaque.insert(POI_KEY, Nbt::Compound(sections));
    let mut chunk = chunk(x, z);
    chunk.opaque = encode_to_vec(&opaque).into();
    chunk
}

/// The syncs of each region file that `take` saw.
fn syncs() -> BTreeMap<std::path::PathBuf, usize> {
    let mut out = BTreeMap::new();
    for step in take() {
        if let Step::SyncData(path) = step {
            *out.entry(path).or_default() += 1;
        }
    }
    out
}

#[test]
fn a_save_syncs_each_region_file_at_most_four_times() {
    let dir = tempfile::tempdir().unwrap();
    let storage = open(dir.path());
    let chunks: Vec<Chunk> = (0..1024)
        .map(|i| with_mob_and_point(i % 32, i / 32))
        .collect();
    let _ = take();
    storage.save(WORLD, &chunks).unwrap();
    let first = syncs();
    assert_eq!(first.len(), 3, "{first:?}");
    assert!(first.values().all(|count| *count <= 4), "{first:?}");
    let loaded = storage.load(WORLD, &[chunks[37].pos]).unwrap();
    let kept = loaded.into_iter().flatten().next().unwrap().opaque;
    let kept = NbtCompound::decode_stored(&mut kept.as_slice()).unwrap();
    assert!(kept.get(ENTITIES_KEY).is_some() && kept.get(POI_KEY).is_some());
}
