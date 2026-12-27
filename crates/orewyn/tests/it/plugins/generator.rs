//! `test:flat`: a world generator that is a WebAssembly plugin (milestone 0.1.0).

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use crate::common;

use std::time::Duration;

use common::plugins;
use orewyn::config::Config;
use orewyn::instance::{Instance, WorldProviders};
use orewyn::tools::testclient::{LoginOutcome, TestClient};

const WORLDS: &str = "[worlds]\nview-distance = 2\n[worlds.\"orewyn:world\"]\nspawn = [0.5, 64.0, 0.5]\ngenerator = ";

async fn joined(instance: &Instance) -> TestClient {
    let mut client = TestClient::connect(instance.local_addr()).await.unwrap();
    assert!(matches!(
        client.login("Steve", |_, _| {}).await.unwrap(),
        LoginOutcome::Finished(_)
    ));
    client.configure(None).await.unwrap();
    client.join().await.unwrap();
    assert!(
        client
            .wait_for_chunks(25, Duration::from_mins(1))
            .await
            .unwrap(),
        "got {:?}",
        client.chunk_positions()
    );
    client
}

/// The block at a grid of positions, in the 5 by 5 chunks around the player.
fn probe(client: &TestClient) -> Vec<Option<u32>> {
    let mut out = Vec::new();
    for x in (-32..48).step_by(7) {
        for z in (-32..48).step_by(5) {
            for y in [-65, -64, -63, 0, 61, 62, 63, 100] {
                out.push(client.block_at(x, y, z));
            }
        }
    }
    out
}

#[tokio::test]
async fn flat_as_webassembly_gives_the_chunks_of_the_native_generator() {
    let dir = plugins::package_of("orewyn_test_flat");
    let text = plugins::config_text(&dir, &format!("{WORLDS}\"test:flat\"\n"));
    let config = Config::from_toml(&text).expect("test config");
    let wasm = Instance::start_full(&config, Vec::new(), None, &WorldProviders::default())
        .await
        .expect("instance starts");
    let from_plugin = probe(&joined(&wasm).await);
    wasm.shutdown().await;

    let text = plugins::config_text(&dir, &format!("{WORLDS}\"test:native-flat\"\n"));
    let config = Config::from_toml(&text).expect("test config");
    let providers = WorldProviders::default().generator("test:native-flat", common::flat::flat());
    let native = Instance::start_full(&config, Vec::new(), None, &providers)
        .await
        .expect("instance starts");
    let from_native = probe(&joined(&native).await);
    native.shutdown().await;

    assert_eq!(from_plugin, from_native);
    let bedrock = common::flat::registry().state_id("minecraft:bedrock", &[]);
    assert!(from_plugin.contains(&bedrock));
}

#[tokio::test]
async fn a_world_that_names_a_generator_that_no_plugin_provides_stops_the_start() {
    let dir = plugins::package_of("orewyn_test_flat");
    let text = plugins::config_text(&dir, &format!("{WORLDS}\"example:nope\"\n"));
    let config = Config::from_toml(&text).expect("test config");
    let Err(e) = Instance::start_full(&config, Vec::new(), None, &WorldProviders::default()).await
    else {
        panic!("the instance must not start");
    };
    let e = e.to_string();
    assert!(
        e.contains("example:nope") && e.contains("orewyn:world-gen/api"),
        "{e}"
    );
}

/// What the generator of a chunk wrote into the chunks around it reaches the client, and so
/// does what its last step wrote.
#[tokio::test]
async fn a_writing_step_and_a_finishing_step_reach_the_client() {
    let dir = plugins::package_of("orewyn_test_spill");
    let text = plugins::config_text(&dir, &format!("{WORLDS}\"test:spill\"\n"));
    let config = Config::from_toml(&text).expect("test config");
    let instance = Instance::start_full(&config, Vec::new(), None, &WorldProviders::default())
        .await
        .expect("instance starts");
    let client = joined(&instance).await;
    let air = client.block_at(8, 100, 8);
    for x in 0..3 {
        for z in 0..3 {
            assert_ne!(client.block_at(x, 100, z), air, "block {x} {z}");
        }
    }
    assert_ne!(client.block_at(0, 101, 0), air);
    instance.shutdown().await;
}

/// The generator has a copy of its own, which a reload replaces.
#[tokio::test]
async fn a_reloaded_generator_still_makes_the_chunks() {
    common::logs::capture();
    let dir = plugins::package_of("orewyn_test_flat");
    let running = common::reload::start(dir, &format!("{WORLDS}\"test:flat\"\n")).await;
    // On a busy machine a reload can pass its budget and roll back; the next write tries
    // again.
    let mut applied = false;
    for _ in 0..6 {
        let from = common::logs::lines().len();
        running.touch_package("orewyn_test_flat");
        applied = running.reload_applied(from, "test:flat").await;
        if applied {
            break;
        }
    }
    assert!(applied);
    let client = joined(&running.instance).await;
    let bedrock = common::flat::registry().state_id("minecraft:bedrock", &[]);
    assert_eq!(client.block_at(0, -64, 0), bedrock);
    running.shutdown().await;
}
