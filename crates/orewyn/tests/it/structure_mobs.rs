//! A structure template that holds a mob spawns the plugin mob that looks like it, when the
//! plugin is on (ADR i0209).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "tests fail loudly"
)]

use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::Other;

use crate::common;
use common::building::registry_id;
use common::plugins;
use common::worlds::{generated_chunks, join};

/// The igloo of seed 4 nearest the origin has a basement, whose template holds a villager
/// and a zombie villager. Players join above it.
const IGLOO: &str = "[worlds]\nview-distance = 2\n[worlds.\"orewyn:world\"]\nseed = \"4\"\n\
    game-mode = \"creative\"\nphysics = \"vanilla:physics\"\nspawn = [-327.5, 120.0, -263.5]\n\
    generator = \"vanilla:overworld\"\nlighting = \"vanilla:lighting\"\n";

/// Where the villagers are that a client is told of, once the chunks around the igloo exist.
/// `test:mobs` has a rule for a mob that looks like a villager, and none for a zombie
/// villager.
async fn villagers(on: bool) -> Vec<(f64, f64, f64)> {
    let dir = plugins::package_of("orewyn_test_mobs").toggle("test:mobs", on);
    let instance = Instance::start(&plugins::config(&dir, IGLOO))
        .await
        .expect("instance starts");
    let (mut ann, _) = join(&instance, "Ann").await;
    generated_chunks(&mut ann).await;
    // One who joins now is told of every mob that is there.
    let (mut bob, _) = join(&instance, "Bob").await;
    let seen = bob.others_for(Duration::from_secs(5)).await.unwrap();
    let kinds = ["villager", "zombie_villager"].map(|name| registry_id("entity_type", name));
    let found = seen
        .iter()
        .filter_map(|other| match other {
            Other::Spawned { kind, position, .. } if kinds.contains(kind) => Some(*position),
            _ => None,
        })
        .collect();
    drop((ann, bob));
    instance.shutdown().await;
    found
}

#[tokio::test]
async fn the_mob_of_an_igloo_basement_appears_while_its_plugin_is_on() {
    let found = villagers(true).await;
    let [(x, y, z)] = found[..] else {
        panic!("one villager: {found:?}\n{:#?}", common::logs::lines());
    };
    // In the basement, which reaches into the chunk north of the igloo.
    assert!(
        (-336.0..-320.0).contains(&x) && (-288.0..-256.0).contains(&z),
        "{x} {z}"
    );
    assert!(y < 90.0, "{y}");
}

#[tokio::test]
async fn the_mob_of_a_template_is_absent_while_its_plugin_is_off() {
    let found = villagers(false).await;
    assert!(found.is_empty(), "{found:?}");
}
