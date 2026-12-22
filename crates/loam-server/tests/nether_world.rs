//! A Nether world (milestone 0.1.1): the dimension type that the client gets, its chunks, and a
//! save folder that it shares with the overworld.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

mod common;

use std::path::Path;
use std::time::Duration;

use common::plugins::{self, stage, world};
use common::worlds::join;
use loam_config::Config;
use loam_server::{Instance, WorldProviders};
use loam_testclient::TestClient;

const NETHER: &str = "minecraft:the_nether";

fn config(worlds: &str) -> Config {
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");
    let text = format!(
        "bind = \"127.0.0.1\"\nport = 0\nonline-mode = false\ndata-dir = {data:?}\n[worlds]\nview-distance = 2\n{worlds}"
    );
    Config::from_toml(&text).expect("test config")
}

fn providers() -> WorldProviders {
    WorldProviders::default().generator("test:flat", common::flat::flat())
}

async fn start(worlds: &str) -> Result<Instance, String> {
    Instance::start_full(&config(worlds), Vec::new(), None, &providers())
        .await
        .map_err(|e| format!("{e:#}"))
}

async fn chunks(client: &mut TestClient) {
    let all = client
        .wait_for_chunks(25, Duration::from_mins(1))
        .await
        .unwrap();
    assert!(all, "got {:?}", client.chunk_positions());
}

fn assert_flat_nether(client: &TestClient) {
    let reg = common::flat::registry();
    let id = |n: &str| reg.state_id(n, &[]);
    assert_eq!(client.dimension_type(), NETHER);
    assert_eq!(client.block_at(5, 0, 5), id("minecraft:bedrock"));
    assert_eq!(client.block_at(5, 126, 5), id("minecraft:stone"));
    assert_eq!(client.block_at(5, 127, 5), id("minecraft:air"));
    assert_eq!(client.block_at(5, -1, 5), None, "nothing below y 0");
    assert_eq!(client.block_at(5, 256, 5), None, "256 blocks high");
    assert_eq!(client.light_at(true, 5, 200, 5), None, "no sky light");
}

#[tokio::test]
async fn a_client_in_a_nether_world_gets_its_dimension_type_and_no_sky_light() {
    let worlds = "[worlds.\"loam:nether\"]\ntype = \"minecraft:the_nether\"\ngenerator = \"test:flat\"\nspawn = [0.5, 128.0, 0.5]\n";
    let instance = start(worlds).await.expect("instance starts");
    let (mut client, joined) = join(&instance, "Ann").await;
    assert_eq!(joined.dimension, "loam:nether");
    chunks(&mut client).await;
    assert_flat_nether(&client);
    instance.shutdown().await;
}

#[tokio::test]
async fn vanilla_lighting_gives_a_nether_world_block_light_and_no_sky_light() {
    let worlds = "[worlds.\"loam:nether\"]\ntype = \"minecraft:the_nether\"\ngenerator = \"test:flat\"\nlighting = \"vanilla:lighting\"\nspawn = [0.5, 128.0, 0.5]\n";
    let instance = start(worlds).await.expect("instance starts");
    let (mut client, _) = join(&instance, "Ann").await;
    chunks(&mut client).await;
    assert_flat_nether(&client);
    assert_eq!(client.light_at(false, 8, 127, 8), Some(15), "the lamp");
    assert_eq!(client.light_at(false, 11, 128, 8), Some(11), "4 steps away");
    assert_eq!(client.light_at(false, 8, 200, 8), Some(0));
    assert_eq!(client.light_at(true, 8, 127, 8), None, "no sky light");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_generator_that_cannot_fill_the_dimension_type_stops_the_start() {
    let worlds = "[worlds.\"loam:nether\"]\ntype = \"minecraft:the_nether\"\ngenerator = \"vanilla:overworld\"\n";
    let Err(e) = start(worlds).await else {
        panic!("the instance must not start");
    };
    assert!(
        e.contains("loam:nether")
            && e.contains("vanilla:overworld")
            && e.contains("supports only minecraft:overworld"),
        "{e}"
    );
}

/// A plugin moves the player from the overworld to the Nether: the client gets the other
/// dimension type and only the chunks of the new world.
#[tokio::test]
async fn a_plugin_moves_a_player_into_the_nether() {
    let dir = stage(&[(
        "loam_test_worlds",
        &[world("test:world-mover-arena", "extension", &[], "")],
    )]);
    let text = plugins::config_text(
        &dir,
        &format!(
            "[worlds]\nview-distance = 2\ndefault = \"loam:lobby\"\n\
             [worlds.\"loam:lobby\"]\ngenerator = \"test:flat\"\nspawn = [0.5, 64.0, 0.5]\n\
             [worlds.\"loam:arena\"]\ntype = \"{NETHER}\"\ngenerator = \"test:flat\"\nspawn = [0.5, 100.0, 0.5]\n"
        ),
    );
    let config = Config::from_toml(&text).expect("test config");
    let instance = Instance::start_full(&config, Vec::new(), None, &providers())
        .await
        .expect("instance starts");
    let (mut client, joined) = join(&instance, "Ann").await;
    assert_eq!(joined.dimension, "loam:lobby");
    let moved = client.next_seen(Duration::from_secs(10)).await.unwrap();
    assert!(
        matches!(&moved, Some(loam_testclient::Seen::Respawn { dimension, .. }) if dimension == "loam:arena"),
        "{moved:?}"
    );
    chunks(&mut client).await;
    assert_flat_nether(&client);
    instance.shutdown().await;
}

/// The overworld and the Nether of one save folder, both saved and both read again.
#[tokio::test]
async fn the_overworld_and_the_nether_share_a_save_folder() {
    let save = tempfile::tempdir().unwrap();
    let path = save.path().to_str().unwrap();
    let table = |id: &str, kind: &str| {
        format!(
            "[worlds.\"{id}\"]\ntype = \"{kind}\"\ngenerator = \"test:flat\"\nstorage = \"vanilla:anvil\"\npath = {path:?}\nspawn = [0.5, 128.0, 0.5]\n"
        )
    };
    let nether = table("loam:world_nether", NETHER);
    let both = format!(
        "default = \"loam:world_nether\"\n{}{nether}",
        table("loam:world", "minecraft:overworld")
    );
    for _ in 0..2 {
        let instance = start(&both).await.expect("instance starts");
        let (mut client, _) = join(&instance, "Ann").await;
        chunks(&mut client).await;
        assert_flat_nether(&client);
        instance.shutdown().await;
    }
    let region = |folder: &str| {
        Path::new(path)
            .join("dimensions/minecraft")
            .join(folder)
            .join("region/r.0.0.mca")
    };
    assert!(region("the_nether").is_file());
    assert!(Path::new(path).join("level.dat").is_file());
}
