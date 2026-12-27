use std::sync::mpsc::channel;
use std::time::Duration;

use orewyn_shared::world::provider::OldChunks;
use orewyn_shared::world::{ChunkPos, Dimension, DimensionType};

use super::{AnvilStorage, lock};
use crate::convert::tests::codec;
use crate::model::world_storage::WorldStorage;

/// A save compresses its chunks while it holds the world. A generator asks for old chunks on
/// every chunk that it makes, so it must not wait for that where no old chunk can be.
#[test]
fn asking_for_an_old_chunk_of_a_new_region_does_not_wait_for_the_world() {
    let dir = tempfile::tempdir().unwrap();
    let storage = AnvilStorage::new(codec());
    let path = dir.path().to_str().unwrap();
    let overworld = DimensionType {
        id: DimensionType::OVERWORLD.to_owned(),
        extent: Dimension::OVERWORLD,
        logical_height: 384,
        has_ceiling: false,
        ambient_light: 0.0,
    };
    storage.open("orewyn:world", path, &overworld).unwrap();
    let storage = std::sync::Arc::new(storage);
    let world = storage.world("orewyn:world").unwrap();
    let held = lock(&world);
    let (answered, answer) = channel();
    let asking = std::sync::Arc::clone(&storage);
    std::thread::Builder::new()
        .name("old-chunk".to_owned())
        .spawn(move || {
            let found = asking.old_chunk("orewyn:world", ChunkPos { x: 40, z: -40 });
            answered.send(found.map(|old| old.is_none())).unwrap();
        })
        .unwrap();
    let got = answer.recv_timeout(Duration::from_secs(10));
    drop(held);
    assert_eq!(got, Ok(Ok(true)));
}
