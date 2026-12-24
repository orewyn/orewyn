//! A world preset as a client sees it: a flat world from the config, which stays flat once
//! its storage holds it.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use crate::common;

use std::time::Duration;

use orewyn::config::Config;
use orewyn::instance::Instance;
use orewyn::tools::testclient::TestClient;

fn config(world: &std::path::Path, preset: &str) -> Config {
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");
    let text = format!(
        "bind = \"127.0.0.1\"\nport = 0\nonline-mode = false\ndata-dir = {data:?}\n\
         [worlds]\nview-distance = 2\n\
         [worlds.\"orewyn:world\"]\nseed = \"1\"\ngenerator = \"vanilla:overworld\"\n\
         storage = \"vanilla:anvil\"\nlighting = \"vanilla:lighting\"\npath = {:?}\n{preset}",
        world.display()
    );
    Config::from_toml(&text).expect("test config")
}

/// What a client that joins sees in the middle of its chunk: the state of each height.
async fn column(config: &Config, name: &str, heights: &[i32]) -> Vec<u32> {
    let instance = Instance::start(config).await.expect("instance starts");
    let mut client = TestClient::connect(instance.local_addr()).await.unwrap();
    client.login(name, |_, _| {}).await.unwrap();
    client.configure(None).await.unwrap();
    client.join().await.unwrap();
    assert!(
        client
            .wait_for_chunks(25, Duration::from_mins(2))
            .await
            .unwrap(),
        "{:#?}",
        common::logs::lines()
    );
    let (cx, cz) = client.view_center().expect("a view centre");
    let states = heights
        .iter()
        .map(|&y| client.block_at(cx * 16 + 8, y, cz * 16 + 8).unwrap())
        .collect();
    drop(client);
    instance.shutdown().await;
    states
}

#[tokio::test]
async fn a_flat_world_shows_its_layers_and_stays_flat() {
    common::logs::capture();
    let dir = tempfile::tempdir().unwrap();
    let world = dir.path().join("world");
    let blocks = common::flat::registry();
    let state = |name: &str| blocks.state_id_or_default(name, &[]).unwrap();
    let want = [
        state("minecraft:bedrock"),
        state("minecraft:sand"),
        state("minecraft:sandstone"),
        state("minecraft:air"),
    ];
    let heights = [-64, -63, -62, -61];
    let flat = "preset = \"flat\"\n[worlds.\"orewyn:world\".flat]\n\
        layers = [\"minecraft:bedrock\", \"minecraft:sand\", \"minecraft:sandstone\"]\n\
        structure-sets = []\n";
    assert_eq!(column(&config(&world, flat), "Steve", &heights).await, want);
    // The save says that it is flat, so the config need not.
    assert_eq!(column(&config(&world, ""), "Steve", &heights).await, want);
}

/// orewyn writes `normal` for every new world, so that must not take the config's preset away.
#[tokio::test]
async fn a_stored_normal_world_takes_the_preset_of_the_config() {
    let dir = tempfile::tempdir().unwrap();
    let world = dir.path().join("world");
    let air = common::flat::registry()
        .state_id_or_default("minecraft:air", &[])
        .unwrap();
    // The start alone writes the files of a new world, with `normal` as its overworld.
    let normal = config(&world, "spawn = [0.5, 100.0, 0.5]\n");
    Instance::start(&normal)
        .await
        .expect("instance starts")
        .shutdown()
        .await;
    let void = "preset = \"flat\"\n[worlds.\"orewyn:world\".flat]\nlayers = []\n";
    // A chunk that the first run cannot have made.
    let void = format!("spawn = [4000.5, 64.0, 4000.5]\n{void}");
    assert_eq!(column(&config(&world, &void), "Steve", &[-64]).await, [air]);
}

#[tokio::test]
async fn a_preset_that_names_an_unknown_biome_stops_the_start() {
    let dir = tempfile::tempdir().unwrap();
    let preset = "preset = \"single_biome_surface\"\nbiome = \"minecraft:nowhere\"\n";
    let started = Instance::start(&config(&dir.path().join("world"), preset)).await;
    let error = started.err().expect("the start fails").to_string();
    assert!(error.contains("minecraft:nowhere"), "{error}");
}
