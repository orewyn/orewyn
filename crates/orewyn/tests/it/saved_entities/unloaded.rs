//! An entity in a chunk that is not loaded is saved too: its chunk loads for it (ADR-0465).

use crate::common::clock;
use crate::common::clock::InGame;
use crate::common::scene;
use std::time::Duration;

use orewyn::kernel::EntityOp;
use orewyn::storage::anvil::WorldFolder;
use orewyn::storage::anvil::entity::EntityChunk;

use super::{COW, DIMENSION, appeared, config, seen, spawn_cow, version};
use crate::common::building::{joined, start};
use orewyn::instance::Instance;

fn spawn_far_cow(instance: &Instance) {
    instance.entity(EntityOp::Spawn {
        world: "orewyn:world".into(),
        uuid: COW,
        kind: "cow".into(),
        data: 0,
        position: [1000.5, 63.0, 1000.5],
    });
}

#[tokio::test]
async fn a_mob_spawned_in_a_chunk_that_is_not_loaded_is_there_after_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let config = config(&dir.path().join("world"));
    let instance = start(&config, "stone").await;
    spawn_far_cow(&instance);
    // Time for a tick to spawn it, and not for its chunk to load by itself each time: the
    // stop loads what is left.
    clock::sleep(Duration::from_millis(200)).await;
    instance.shutdown().await;
    let saved = WorldFolder::new(dir.path().join("world")).entities(DIMENSION, false);
    let saved = EntityChunk::load(&mut saved.unwrap(), 62, 62, version()).unwrap();
    assert!(
        saved.is_some_and(|c| !c.entities.is_empty()),
        "the stop saves it"
    );

    let instance = scene::start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    scene::teleport(&instance, "Ann", [1000.0, 63.0, 1000.0]);
    appeared(&seen(&mut ann).await, COW).expect("the cow is saved");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_mob_teleported_to_a_chunk_that_is_not_loaded_is_saved_while_the_instance_runs() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world");
    let config = config(&path);
    let instance = scene::start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    spawn_cow(&instance);
    appeared(&seen(&mut ann).await, COW).expect("the cow is shown");
    scene::teleport(&instance, &COW.to_string(), [1000.0, 63.0, 1000.0]);

    // Its chunk loads for it, is saved and leaves again.
    let saved = || {
        let mut regions = WorldFolder::new(&path).entities(DIMENSION, false).ok()?;
        EntityChunk::load(&mut regions, 62, 62, version()).ok()?
    };
    let deadline = clock::now() + Duration::from_secs(30);
    while saved().is_none_or(|c| c.entities.is_empty()) {
        assert!(clock::now() < deadline, "the cow is not saved");
        ann.others_in(Duration::from_millis(500)).await.unwrap();
    }
    instance.shutdown().await;
}
