//! Chunks to the client: a world with a generator sends the chunks around the player.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

mod common;

use std::time::Duration;

use loam_config::Config;
use loam_server::{Instance, WorldProviders};
use loam_testclient::{LoginOutcome, TestClient};

const CONFIG: &str = "online-mode = false\n[worlds]\nview-distance = 2\n[worlds.\"loam:world\"]\ngenerator = \"test:flat\"\n";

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
    let deadline = std::time::Instant::now() + Duration::from_secs(20);
    while client.view_center() != Some((10, 0)) || client.block_at(162, 0, 3).is_none() {
        assert!(
            std::time::Instant::now() < deadline,
            "{:?}",
            client.chunk_positions()
        );
        client.seen_for(Duration::from_millis(100)).await.unwrap();
    }
    let at = client.chunk_positions();
    assert!(at.contains(&(12, 2)) && at.contains(&(8, -2)), "{at:?}");
    assert!(
        !at.contains(&(0, 0)),
        "the old chunks are forgotten: {at:?}"
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn a_world_with_no_generator_sends_no_chunks() {
    let instance = start("online-mode = false\n").await;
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
        "bind = \"127.0.0.1\"\nport = 0\ndata-dir = {data:?}\n[worlds.\"loam:world\"]\ngenerator = \"nobody:gen\"\n"
    );
    let config = Config::from_toml(&text).expect("test config");
    let err = Instance::start_full(&config, Vec::new(), None, &WorldProviders::default())
        .await
        .err()
        .expect("the start fails");
    assert!(err.to_string().contains("nobody:gen"), "{err}");
}
