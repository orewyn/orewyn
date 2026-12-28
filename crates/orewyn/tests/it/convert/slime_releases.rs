//! Slime maps of versions 9 to 11: a client sees what the tools of their time were given.

use crate::common;
use crate::common::clock::count_ticks;
use crate::common::flat::{config, flat, registry};

use std::time::Duration;

use orewyn::instance::{Instance, WorldProviders};
use orewyn::tools::testclient::TestClient;

/// Loads `map` and checks the blocks and entities that a client is shown.
async fn joins(map: &[u8]) {
    common::logs::capture();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world.slime");
    std::fs::write(&path, map).unwrap();
    let providers = WorldProviders::default().generator("test:flat", flat());
    let config = config("slime:storage", &path);
    let instance = Instance::start_full(&config, Vec::new(), None, &providers)
        .await
        .inspect(count_ticks)
        .unwrap();
    let mut client = TestClient::connect(instance.local_addr()).await.unwrap();
    client.join_offline("Steve").await.unwrap();
    let got = client.wait_for_chunks(25, Duration::from_secs(30)).await;
    assert!(got.unwrap(), "{:#?}", common::logs::lines());

    let r = registry();
    let id = |name: &str, with: &[(&str, &str)]| r.state_id(name, with);
    let none: &[(&str, &str)] = &[];
    assert_eq!(client.block_at(1, 64, 1), id("minecraft:stone", none));
    assert_eq!(client.block_at(1, -60, 1), id("minecraft:gold_block", none));
    let copper = id("minecraft:copper_block", none);
    assert_eq!(client.block_at(-20, 70, -20), copper);
    let chest = id(
        "minecraft:chest",
        &[
            ("facing", "east"),
            ("type", "single"),
            ("waterlogged", "false"),
        ],
    );
    assert_eq!(client.block_at(2, 64, 1), chest);
    let stairs = [
        ("facing", "east"),
        ("half", "top"),
        ("shape", "straight"),
        ("waterlogged", "false"),
    ];
    assert_eq!(
        client.block_at(3, 64, 1),
        id("minecraft:oak_stairs", &stairs)
    );

    let until = tokio::time::Instant::now() + Duration::from_secs(10);
    while client.entities().count() < 2 {
        assert!(tokio::time::Instant::now() < until, "no entities");
        let step = tokio::time::Instant::now() + Duration::from_millis(100);
        client.pump_play(step.into()).await.unwrap();
    }
    // Heights are left out: the pig is a live mob of the instance and has moved on.
    let mut at: Vec<_> = client
        .entities()
        .map(|e| (e.position.0, e.position.2))
        .collect();
    at.sort_by(|a, b| a.0.total_cmp(&b.0));
    assert_eq!(at, [(4.5, 4.5), (6.5, 6.5)]);
    drop(client);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_client_joins_a_version_9_map() {
    joins(include_bytes!(
        "../../../../orewyn-slime/tests/fixtures/v9.slime"
    ))
    .await;
}

#[tokio::test]
async fn a_client_joins_a_version_10_map() {
    joins(include_bytes!(
        "../../../../orewyn-slime/tests/fixtures/v10.slime"
    ))
    .await;
}

#[tokio::test]
async fn a_client_joins_a_version_11_map() {
    joins(include_bytes!(
        "../../../../orewyn-slime/tests/fixtures/v11.slime"
    ))
    .await;
}
