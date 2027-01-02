use std::sync::mpsc::channel;
use std::sync::{Arc, PoisonError};
use std::time::Duration;

use orewyn_shared::world::{Chunk, ChunkPos, Dimension, DimensionType};

use super::AnvilStorage;
use crate::convert::tests::codec;
use crate::model::world_storage::WorldStorage;

mod syncs;

const WORLD: &str = "orewyn:world";

fn open(path: &std::path::Path) -> Arc<AnvilStorage> {
    let storage = AnvilStorage::new(codec());
    let overworld = DimensionType {
        id: DimensionType::OVERWORLD.to_owned(),
        extent: Dimension::OVERWORLD,
        logical_height: 384,
        has_ceiling: false,
        ambient_light: 0.0,
    };
    let path = path.to_str().unwrap();
    storage.open(WORLD, path, &overworld).unwrap();
    Arc::new(storage)
}

fn chunk(x: i32, z: i32) -> Chunk {
    let codec = codec();
    let formats = codec.registries.formats();
    Chunk::empty(ChunkPos { x, z }, codec.dimension, formats, 0, 0)
}

/// Threads take turns for each region file, not for the world.
#[test]
fn a_region_file_in_use_does_not_hold_up_the_rest_of_the_world() {
    let dir = tempfile::tempdir().unwrap();
    let storage = open(dir.path());
    let world = storage.world(WORLD).unwrap();
    let file = world.regions.hold(0, 0);
    let held = file.lock().unwrap_or_else(PoisonError::into_inner);
    let (answered, answer) = channel();
    let other = Arc::clone(&storage);
    std::thread::Builder::new()
        .name("other-region".to_owned())
        .spawn(move || {
            other.save(WORLD, &[chunk(40, 0)]).unwrap();
            let loaded = other.load(WORLD, &[ChunkPos { x: 40, z: 0 }]);
            answered.send(loaded.map(|found| found.len())).unwrap();
        })
        .unwrap();
    let got = answer.recv_timeout(Duration::from_secs(10));
    drop(held);
    assert_eq!(got, Ok(Ok(1)));
}

/// Saves and loads of one region file at the same time keep every chunk whole.
#[test]
fn threads_that_share_a_region_file_lose_no_chunk() {
    let dir = tempfile::tempdir().unwrap();
    let storage = open(dir.path());
    let positions = |row: i32| (0..16).map(move |x| ChunkPos { x, z: row });
    std::thread::scope(|scope| {
        for row in 0..4 {
            let storage = &storage;
            scope.spawn(move || {
                let chunks: Vec<Chunk> = positions(row).map(|p| chunk(p.x, p.z)).collect();
                for _ in 0..4 {
                    storage.save(WORLD, &chunks).unwrap();
                    let at: Vec<ChunkPos> = positions(row).collect();
                    let loaded = storage.load(WORLD, &at).unwrap();
                    assert!(loaded.iter().flatten().map(|c| c.pos).eq(at));
                }
            });
        }
    });
    assert_eq!(storage.chunks(WORLD).unwrap().len(), 64);
}
