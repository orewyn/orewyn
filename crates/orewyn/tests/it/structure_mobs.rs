//! The mobs of structure templates appear with their new chunk, and one that a plugin's spawn
//! rule looks like appears as the plugin's (ADR i0209).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "tests fail loudly"
)]

use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::ShownEntity;

use crate::common;
use common::building::registry_id;
use common::plugins;
use common::worlds::{generated_chunks, join};

/// The igloo of seed 4 nearest the origin has a basement, whose template holds a villager
/// and a zombie villager. Players join above it.
const IGLOO: &str = "[worlds]\nview-distance = 2\n[worlds.\"orewyn:world\"]\nseed = \"4\"\n\
    game-mode = \"creative\"\nphysics = \"vanilla:physics\"\nspawn = [-327.5, 120.0, -263.5]\n\
    generator = \"vanilla:overworld\"\nlighting = \"vanilla:lighting\"\n";

/// The villager and the zombie villager that a client is told of once the chunks around the
/// igloo exist. `test:mobs` has a rule for a mob that looks like a villager, and none for a
/// zombie villager.
async fn basement(on: bool) -> [ShownEntity; 2] {
    let dir = plugins::package_of("orewyn_test_mobs").toggle("test:mobs", on);
    let instance = Instance::start(&plugins::config(&dir, IGLOO))
        .await
        .expect("instance starts");
    // A zombie villager that spawns in a cave nearby would be a second one.
    instance.command("gamerule spawn_mobs false");
    let (mut ann, _) = join(&instance, "Ann").await;
    generated_chunks(&mut ann).await;
    // One who joins now is told of every mob that is there.
    let (mut bob, _) = join(&instance, "Bob").await;
    bob.others_for(Duration::from_secs(5)).await.unwrap();
    let found = ["villager", "zombie_villager"].map(|name| {
        let kind = registry_id("entity_type", name);
        let of: Vec<_> = bob.entities().filter(|e| e.kind == kind).collect();
        let [one] = of[..] else {
            panic!("one {name}: {of:?}\n{:#?}", common::logs::lines());
        };
        one.clone()
    });
    drop((ann, bob));
    instance.shutdown().await;
    found
}

/// In the basement, which reaches into the chunk north of the igloo.
fn assert_in_basement(mob: &ShownEntity) {
    let (x, y, z) = mob.position;
    assert!(
        (-336.0..-320.0).contains(&x) && (-288.0..-256.0).contains(&z) && y < 90.0,
        "{mob:?}"
    );
}

#[tokio::test]
async fn the_mobs_of_an_igloo_basement_appear_with_its_new_chunk() {
    let [villager, zombie] = basement(false).await;
    assert_in_basement(&villager);
    assert_in_basement(&zombie);
    // Vanilla's own villager shows its profession.
    assert!(!villager.metadata.is_empty(), "{villager:?}");
}

#[tokio::test]
async fn a_mob_that_a_plugin_rule_looks_like_appears_once_as_the_plugins() {
    let [villager, zombie] = basement(true).await;
    assert_in_basement(&villager);
    assert_in_basement(&zombie);
    assert!(villager.metadata.is_empty(), "{villager:?}");
}
