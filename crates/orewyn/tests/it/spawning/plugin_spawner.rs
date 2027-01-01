//! A plugin runs the spawners in place of the instance (`test:spawner`, ADR-2573): a client
//! sees the mobs that it spawns, which the provider of the world's mobs moves and the world
//! keeps.

use std::path::Path;

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Other, TestClient};

use crate::common;
use crate::mobs_hurt::{next, spawned};
use common::building::{HOTBAR, joined, passes, until_holds as holds, world};
use common::holds::until_holds;
use common::mobs::shown;
use common::movement::{teleport, walk};
use common::plugins;
use common::scene;
use common::worlds::{others_until, stays, until};

const SPAWNER: [i32; 3] = [4, 63, 0];
const NOON: u64 = 6_000;
const MIDNIGHT: u64 = 18_000;

/// An instance with the plugin, and the herd that moves its mobs.
async fn instance(storage: &Path) -> (Instance, TestClient) {
    let dir = plugins::packages_of(&[
        "orewyn_test_flat",
        "orewyn_test_herd",
        "orewyn_test_spawner",
    ]);
    let dir = scene::add(dir);
    let config = format!(
        "{}physics = \"vanilla:physics\"\nmobs = \"test:herd\"\n",
        world("creative", 0.5, Some(storage))
    );
    let instance = plugins::start(&dir, &config).await;
    scene::gamerule(&instance, "spawn_mobs", false);
    scene::gamerule(&instance, "advance_time", false);
    scene::time(&instance, NOON);
    let ann = joined(&instance, "Ann").await;
    (instance, ann)
}

/// Places a spawner of one `kind` at a time, with `more` of its spawn data.
fn place(instance: &Instance, kind: &str, more: &str) {
    let spawner = format!(
        "spawner{{SpawnData:{{entity:{{id:\"minecraft:{kind}\"}}{more}}},MaxNearbyEntities:1}}"
    );
    scene::block(instance, SPAWNER, &spawner);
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
    stays(&mut ann, 1_000, |c| shown(c, "cow") == 1).await;
    scene::block(&server, SPAWNER, "air");
    passes(&mut ann, [4, 63, 0], "air").await;
    let after = others_until(&mut ann, |got| moved(got, cow)).await;
    let [x, y, z] = last_place(&after, cow);
    server.shutdown().await;

    let (server, mut ann) = instance(storage.path()).await;
    // The client is told of the mobs around it anew where it comes.
    scene::teleport(&server, "Ann", [1000.5, 63.0, 0.5]);
    let read = async |c: &mut TestClient, time| c.seen_for(time).await;
    until(&mut ann, read, |got| got.iter().any(teleport)).await;
    until_holds(&mut ann, |c| shown(c, "cow") == 0).await;
    scene::teleport(&server, "Ann", [x, y, z]);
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
    passes(&mut ann, [4, 63, 0], "spawner").await;
    stays(&mut ann, 2_000, |c| shown(c, "husk") == 0).await;
    scene::time(&server, MIDNIGHT);
    next(&mut ann, |s| !spawned(s, "husk").is_empty()).await;
    server.shutdown().await;
}

#[tokio::test]
async fn without_a_plugin_a_spawner_spawns_nothing_and_takes_an_egg() {
    let config = world("creative", 0.5, None);
    let server = scene::start(&config, "stone").await;
    scene::gamerule(&server, "advance_time", false);
    scene::time(&server, MIDNIGHT);
    let mut ann = joined(&server, "Ann").await;
    place(&server, "silverfish", "");
    passes(&mut ann, [4, 63, 0], "spawner").await;
    stays(&mut ann, 3_000, |c| shown(c, "silverfish") == 0).await;
    scene::give(&server, "Ann", "cow_spawn_egg", 1);
    holds(&mut ann, HOTBAR, "cow_spawn_egg").await;
    let up = orewyn::protocol::generated::types::BlockFace::Up;
    ann.use_item_on([4, 63, 0], up, 1).await.unwrap();
    until_holds(&mut ann, |c| {
        let entity = c.block_entity_at(4, 63, 0);
        entity.is_some_and(|(_, data)| format!("{data:?}").contains("minecraft:cow"))
    })
    .await;
    let (_, data) = ann.block_entity_at(4, 63, 0).expect("the block entity");
    assert!(format!("{data:?}").contains("minecraft:cow"), "{data:?}");
    server.shutdown().await;
}

#[tokio::test]
async fn a_plugins_weighted_plate_counts_every_entity_on_it() {
    common::logs::capture();
    let storage = tempfile::tempdir().unwrap();
    let dir = plugins::packages_of(&[
        "orewyn_test_flat",
        "orewyn_test_scene",
        "orewyn_test_spawner",
    ]);
    let config = world("creative", 0.5, Some(storage.path()));
    let server = plugins::start(&dir, &config).await;
    let mut ann = joined(&server, "Ann").await;
    scene::block(
        &server,
        [6, 63, 2],
        "minecraft:heavy_weighted_pressure_plate",
    );
    scene::block(
        &server,
        [2, 63, 2],
        "minecraft:light_weighted_pressure_plate",
    );
    for kind in ["minecraft:sand", "minecraft:gravel"] {
        scene::item(&server, [2, 63, 2], kind);
    }
    passes(
        &mut ann,
        [2, 63, 2],
        "light_weighted_pressure_plate[power=2]",
    )
    .await;
    // The heavy plate counts the living alone: Ann, and no item.
    scene::item(&server, [6, 63, 2], "minecraft:sand");
    walk(&mut ann, &[[6.5, 63.0, 2.5]]).await;
    passes(
        &mut ann,
        [6, 63, 2],
        "heavy_weighted_pressure_plate[power=1]",
    )
    .await;
    server.shutdown().await;
}
