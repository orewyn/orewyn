//! A plugin runs the spawners in place of the instance (`test:spawner`, ADR-2573): a client
//! sees the mobs that it spawns, which the provider of the world's mobs moves and the world
//! keeps.

use std::path::Path;

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Other, TestClient};

use crate::common;
use crate::mobs_hurt::{next, spawned};
use common::building::{joined, world};
use common::plugins;
use common::worlds::{others, others_until};

/// An instance with the plugin, whose own spawners are off, and the herd that moves its mobs.
async fn instance(storage: &Path) -> (Instance, TestClient) {
    let dir = plugins::packages_of(&[
        "orewyn_test_flat",
        "orewyn_test_herd",
        "orewyn_test_spawner",
    ])
    .toggle("vanilla:spawners", false);
    let config = format!(
        "{}physics = \"vanilla:physics\"\nmobs = \"test:herd\"\n",
        world("creative", 0.5, Some(storage))
    );
    let instance = plugins::start(&dir, &config).await;
    instance.command("gamerule spawn_mobs false");
    instance.command("gamerule advance_time false");
    instance.command("time set noon");
    let ann = joined(&instance, "Ann").await;
    (instance, ann)
}

/// Places a spawner of one `kind` at a time, with `more` of its spawn data.
fn place(instance: &Instance, kind: &str, more: &str) {
    instance.command(&format!(
        "setblock 4 63 0 spawner{{SpawnData:{{entity:{{id:\"minecraft:{kind}\"}}{more}}},\
         MaxNearbyEntities:1}}"
    ));
}

fn moved(seen: &[Other], mob: i32) -> bool {
    seen.iter()
        .any(|o| matches!(o, Other::Moved { id, .. } if *id == mob))
}

#[tokio::test]
async fn a_plugins_spawner_brings_a_mob_that_the_world_moves_and_keeps() {
    let storage = tempfile::tempdir().unwrap();
    let (server, mut ann) = instance(storage.path()).await;
    place(&server, "cow", ",custom_spawn_rules:{}");
    let seen = next(&mut ann, |s| !spawned(s, "cow").is_empty()).await;
    let cow = spawned(&seen, "cow")[0];
    // The herd walks its cows ahead.
    others_until(&mut ann, |got| moved(got, cow)).await;
    // The limit holds, by the count of the instance.
    let later = others(&mut ann, 1_000).await;
    assert!(spawned(&later, "cow").is_empty(), "{later:#?}");
    server.command("setblock 4 63 0 air");
    let [x, y, z] = last_place(&others(&mut ann, 500).await, cow);
    server.shutdown().await;

    let (server, mut ann) = instance(storage.path()).await;
    // The client is told of the mobs around it anew where it comes.
    server.command("tp Ann 1000.5 63 0.5");
    others(&mut ann, 1_000).await;
    server.command(&format!("tp Ann {x} {y} {z}"));
    next(&mut ann, |s| !spawned(s, "cow").is_empty()).await;
    server.shutdown().await;
}

/// Where the mob was last seen to be.
fn last_place(seen: &[Other], mob: i32) -> [f64; 3] {
    let mut places = seen.iter().filter_map(|o| match o {
        Other::Moved { id, position, .. } if *id == mob => Some(*position),
        _ => None,
    });
    let (x, y, z) = places.next_back().expect("the mob goes on walking");
    [x, y, z]
}

#[tokio::test]
async fn a_plugins_spawn_keeps_the_rules_of_the_type_and_takes_its_data() {
    let storage = tempfile::tempdir().unwrap();
    let (server, mut ann) = instance(storage.path()).await;
    // A monster needs the dark.
    place(&server, "husk", "");
    let seen = others(&mut ann, 2_000).await;
    assert!(spawned(&seen, "husk").is_empty(), "{seen:#?}");
    server.command("time set midnight");
    next(&mut ann, |s| !spawned(s, "husk").is_empty()).await;
    server.shutdown().await;
}

#[tokio::test]
async fn without_its_own_spawners_the_instance_spawns_nothing_and_takes_an_egg() {
    let config = format!(
        "{}[plugins]\n\"vanilla:spawners\" = false\n",
        world("creative", 0.5, None)
    );
    let server = common::building::start(&config, "stone").await;
    server.command("gamerule advance_time false");
    server.command("time set midnight");
    let mut ann = joined(&server, "Ann").await;
    place(&server, "silverfish", "");
    let seen = others(&mut ann, 3_000).await;
    assert!(spawned(&seen, "silverfish").is_empty(), "{seen:#?}");
    server.command("give Ann cow_spawn_egg");
    others(&mut ann, 500).await;
    let up = orewyn::protocol::generated::types::BlockFace::Up;
    ann.use_item_on([4, 63, 0], up, 1).await.unwrap();
    common::worlds::seen(&mut ann, 1_000).await;
    let (_, data) = ann.block_entity_at(4, 63, 0).expect("the block entity");
    assert!(format!("{data:?}").contains("minecraft:cow"), "{data:?}");
    server.shutdown().await;
}
