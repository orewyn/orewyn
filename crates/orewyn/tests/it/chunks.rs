//! Chunks to the client: a world with a generator sends the chunks around the player.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use crate::common;

use std::time::Duration;

use orewyn::config::Config;
use orewyn::instance::{Instance, WorldProviders};
use orewyn::tools::testclient::{LoginOutcome, TestClient};
use orewyn_shared::world::HeightmapKind;

const CONFIG: &str = "online-mode = false\n[worlds]\nview-distance = 2\n[worlds.\"orewyn:world\"]\ngenerator = \"test:flat\"\nspawn = [0.5, 63.0, 0.5]\n";

async fn start(extra: &str) -> Instance {
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");
    let text = format!("bind = \"127.0.0.1\"\nport = 0\ndata-dir = {data:?}\n{extra}");
    let config = Config::from_toml(&text).expect("test config");
    let providers = WorldProviders::default().generator("test:flat", common::flat::flat());
    Instance::start_full(&config, Vec::new(), None, &providers)
        .await
        .expect("instance starts")
}

async fn joined(instance: &Instance) -> TestClient {
    let mut client = TestClient::connect(instance.local_addr()).await.unwrap();
    assert!(matches!(
        client.login("Steve", |_, _| {}).await.unwrap(),
        LoginOutcome::Finished(_)
    ));
    client.configure(None).await.unwrap();
    client.join().await.unwrap();
    client.recipe_book = false;
    client
}

#[tokio::test]
async fn a_player_gets_the_chunks_around_it_with_blocks_and_light() {
    let instance = start(CONFIG).await;
    let mut client = joined(&instance).await;
    assert!(
        client
            .wait_for_chunks(25, Duration::from_secs(20))
            .await
            .unwrap(),
        "got {:?}",
        client.chunk_positions()
    );
    assert_eq!(client.view_center(), Some((0, 0)));
    let reg = common::flat::registry();
    let id = |n: &str| reg.state_id(n, &[]);
    assert_eq!(client.block_at(5, -64, 5), id("minecraft:bedrock"));
    assert_eq!(client.block_at(-20, 0, 17), id("minecraft:stone"));
    assert_eq!(client.block_at(5, 63, 5), id("minecraft:air"));
    // No lighting provider: full sky light, no block light.
    assert_eq!(client.light_at(true, 5, 100, 5), Some(15));
    assert_eq!(client.light_at(false, 5, 100, 5), Some(0));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_void_world_sends_heightmaps_that_follow_its_blocks() {
    let cfg = "online-mode = false\n[worlds]\nview-distance = 2\n\
        [worlds.\"orewyn:world\"]\nphysics = \"vanilla:physics\"\nspawn = [0.5, 63.0, 0.5]\n";
    let instance = start(cfg).await;
    let height = |c: &TestClient, x| c.height_at(HeightmapKind::MotionBlocking, x, 0);
    let mut first = joined(&instance).await;
    let wait = Duration::from_secs(20);
    assert!(first.wait_for_chunks(25, wait).await.unwrap());
    assert_eq!(height(&first, 2), Some(-64));
    instance.command("setblock 2 63 0 stone");
    let stone = common::flat::registry().state_id("minecraft:stone", &[]);
    let deadline = tokio::time::Instant::now() + wait;
    while first.block_at(2, 63, 0) != stone && tokio::time::Instant::now() < deadline {
        first.seen_for(Duration::from_millis(100)).await.unwrap();
    }
    // A client that joins now gets the chunk as it is.
    let mut second = TestClient::connect(instance.local_addr()).await.unwrap();
    second.login("Alex", |_, _| {}).await.unwrap();
    second.configure(None).await.unwrap();
    second.join().await.unwrap();
    assert!(second.wait_for_chunks(25, wait).await.unwrap());
    assert_eq!(height(&second, 2), Some(64));
    assert_eq!(height(&second, 3), Some(-64));
    instance.shutdown().await;
}

#[tokio::test]
async fn vanilla_lighting_lights_the_chunks_the_client_gets() {
    let cfg = format!("{CONFIG}lighting = \"vanilla:lighting\"\n");
    let instance = start(&cfg).await;
    let mut client = joined(&instance).await;
    assert!(
        client
            .wait_for_chunks(25, Duration::from_mins(1))
            .await
            .unwrap()
    );
    assert_eq!(client.light_at(true, 5, 100, 5), Some(15));
    assert_eq!(client.light_at(true, 5, -30, 5), Some(0));
    assert_eq!(client.light_at(false, 5, 100, 5), Some(0));
    instance.shutdown().await;
}

#[tokio::test]
async fn crossing_chunks_moves_the_view_and_forgets_the_old_ones() {
    let instance = start(CONFIG).await;
    let mut client = joined(&instance).await;
    assert!(
        client
            .wait_for_chunks(25, Duration::from_secs(20))
            .await
            .unwrap()
    );
    client.move_to(160.5, 64.0, 0.5).await.unwrap();
    // The view settles on exactly the 5 by 5 chunks around the new centre: the new ones
    // arrived and the old ones were forgotten. Wait for that state, not for a time.
    let want: Vec<(i32, i32)> = (-2..=2)
        .flat_map(|dz| (8..=12).map(move |x| (x, dz)))
        .collect();
    let deadline = std::time::Instant::now() + Duration::from_mins(1);
    loop {
        let mut at = client.chunk_positions();
        at.sort_by_key(|&(x, z)| (z, x));
        if client.view_center() == Some((10, 0)) && at == want {
            break;
        }
        assert!(std::time::Instant::now() < deadline, "{at:?}");
        client.seen_for(Duration::from_millis(100)).await.unwrap();
    }
    instance.shutdown().await;
}

#[tokio::test]
async fn a_world_with_no_generator_sends_no_chunks() {
    let instance =
        start("online-mode = false\ngamemode = \"spectator\"\n[worlds.\"orewyn:world\"]\n").await;
    let mut client = joined(&instance).await;
    let seen = client.seen_for(Duration::from_millis(500)).await.unwrap();
    assert!(seen.is_empty());
    assert!(client.chunk_positions().is_empty());
    instance.shutdown().await;
}

#[tokio::test]
async fn a_world_that_names_a_missing_generator_stops_the_start() {
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");
    let text = format!(
        "bind = \"127.0.0.1\"\nport = 0\ndata-dir = {data:?}\n[worlds.\"orewyn:world\"]\ngenerator = \"nobody:gen\"\n"
    );
    let config = Config::from_toml(&text).expect("test config");
    let err = Instance::start_full(&config, Vec::new(), None, &WorldProviders::default())
        .await
        .err()
        .expect("the start fails");
    assert!(err.to_string().contains("nobody:gen"), "{err}");
}
