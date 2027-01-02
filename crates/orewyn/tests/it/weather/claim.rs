//! A plugin that holds the weather ticks decides what the weather leaves on blocks: `test:crops`
//! marks the ground of each column with what falls there, and the core forms no ice or snow
//! and fills no cauldron
//! ([ADR-3980](../../../../../docs/adr/ADR-3980-plugins-do-what-the-weather-leaves-on-blocks.md)).

use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::TestClient;

use crate::common::building::{joined, state, state_of};
use crate::common::clock;
use crate::common::holds::until_holds;
use crate::common::logs;
use crate::common::plugins::{self, Dir, stage};
use crate::common::scene;
use crate::common::worlds::{seen, stays};

/// An instance of one flat biome whose weather ticks `test:crops` holds, with a client in it.
async fn start(biome: &str) -> (Dir, Instance, TestClient) {
    logs::capture();
    let crops = "id = \"test:crops\"\nversion = \"1.0.0\"\nweather-ticks = true\n\
         [permissions]\nrequest = [\"host:blocks/behaviour\", \"host:blocks/read\", \"host:blocks/write\", \"host:log/write\", \"host:players/state\", \"host:display/write\", \"host:progress/write\"]\n";
    let dir = stage(&[
        ("orewyn_test_crops", &[crops.to_owned()]),
        ("orewyn_test_scene", &[scene::plugin()]),
    ]);
    let world = format!(
        "[worlds]\nview-distance = 2\n[worlds.\"orewyn:world\"]\ngame-mode = \"creative\"\n\
         generator = \"orewyn:flat\"\nlighting = \"vanilla:lighting\"\nspawn = [0.5, -60.0, 0.5]\n\
         preset = \"flat\"\nbiome = \"{biome}\"\n[worlds.\"orewyn:world\".flat]\n\
         layers = [\"minecraft:bedrock\", \"3*minecraft:stone\"]\n"
    );
    let instance = plugins::start(&dir, &world).await;
    let client = joined(&instance, "Ann").await;
    scene::gamerule(&instance, "random_tick_speed", 200);
    (dir, instance, client)
}

/// Waits until the client sees `block` as the ground of some column near the spawn.
async fn marked(client: &mut TestClient, block: &str) {
    let want = state(block);
    let deadline = clock::now() + Duration::from_secs(90);
    while !(0..16).any(|x| (0..16).any(|z| client.block_at(x, -61, z) == want)) {
        assert!(clock::now() < deadline, "no {block}");
        seen(client, 200).await;
    }
}

#[tokio::test]
async fn the_plugin_of_the_weather_ticks_alone_says_what_the_cold_leaves() {
    let (_dir, instance, mut ann) = start("minecraft:snowy_plains").await;
    scene::block(&instance, [2, -61, 2], "water");
    scene::block(&instance, [6, -60, 6], "cauldron");
    // Dry columns come too, with nothing that falls.
    marked(&mut ann, "iron_block").await;
    scene::weather(&instance, "rain");
    marked(&mut ann, "gold_block").await;
    let water = state("water");
    let empty = state_of("cauldron");
    let air = state("air");
    stays(&mut ann, 3000, |c| {
        c.block_at(2, -61, 2) == water
            && c.block_at(6, -60, 6) == empty
            && c.block_at(4, -60, 4) == air
    })
    .await;
    instance.shutdown().await;
}

#[tokio::test]
async fn rain_reaches_the_plugin_as_rain_and_a_failure_keeps_the_claim() {
    let (_dir, instance, mut ann) = start("minecraft:plains").await;
    scene::weather(&instance, "rain");
    marked(&mut ann, "diamond_block").await;
    scene::fill(&instance, [0, -61, 0], [15, -61, 15], "obsidian");
    scene::fill(&instance, [0, -60, 0], [15, -60, 7], "cauldron");
    // The plugin fails on the obsidian, and the core still fills no cauldron.
    let empty = state_of("cauldron");
    until_holds(&mut ann, |c| c.block_at(0, -60, 0) == empty).await;
    stays(&mut ann, 3000, |c| {
        (0..16).all(|x| (0..8).all(|z| c.block_at(x, -60, z) == empty))
    })
    .await;
    assert!(
        logs::lines()
            .iter()
            .any(|l| l.contains("the plugin trapped")),
        "{:#?}",
        logs::lines()
    );
    instance.shutdown().await;
}
