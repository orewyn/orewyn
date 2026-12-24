//! The block entities that the vanilla generator fills reach a client, with the type and the
//! data that the vanilla server would send.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use crate::common;

use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::config::Config;
use orewyn::protocol::Nbt;
use orewyn::tools::testclient::{LoginOutcome, TestClient};

/// A seed with a dungeon whose spawner is at [`SPAWNER`].
const SEED: i64 = 1;
const SPAWNER: (i32, i32, i32) = (77, -16, 8);

fn config(world: &std::path::Path) -> Config {
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");
    let (x, z) = (SPAWNER.0, SPAWNER.2);
    let text = format!(
        "bind = \"127.0.0.1\"\nport = 0\nonline-mode = false\ndata-dir = {data:?}\n\
         [worlds]\nview-distance = 2\n\
         [worlds.\"orewyn:world\"]\nseed = \"{SEED}\"\ngenerator = \"vanilla:overworld\"\n\
         storage = \"vanilla:anvil\"\nlighting = \"vanilla:lighting\"\npath = {:?}\n\
         spawn = [{x}.0, 100.0, {z}.0]\n",
        world.display()
    );
    Config::from_toml(&text).expect("test config")
}

/// The protocol ID of a block entity type in the registry report.
fn type_id(name: &str) -> i32 {
    let path = common::vanilla::dir().join("reports/registries.json");
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let id = &report["minecraft:block_entity_type"]["entries"][name]["protocol_id"];
    i32::try_from(id.as_i64().unwrap()).unwrap()
}

#[tokio::test]
async fn a_client_receives_the_spawner_of_a_generated_dungeon() {
    common::logs::capture();
    let dir = tempfile::tempdir().unwrap();
    let instance = Instance::start(&config(&dir.path().join("world")))
        .await
        .expect("instance starts");
    let mut client = TestClient::connect(instance.local_addr()).await.unwrap();
    assert!(matches!(
        client.login("Steve", |_, _| {}).await.unwrap(),
        LoginOutcome::Finished(_)
    ));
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
    let (x, y, z) = SPAWNER;
    let (kind, data) = client.block_entity_at(x, y, z).expect("the spawner");
    assert_eq!(kind, type_id("minecraft:mob_spawner"));
    let Some(Nbt::Compound(data)) = data else {
        panic!("a spawner sends its data");
    };
    assert!(data.get("SpawnData").is_some(), "{data:?}");
    assert!(data.get("SpawnPotentials").is_none(), "{data:?}");
    drop(client);
    instance.shutdown().await;
}
