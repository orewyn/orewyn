//! `vanilla:anvil`: a world that orewyn saves comes back after a restart, and a world that vanilla
//! made opens with no generator.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use crate::common;

mod linked_folders;

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use orewyn::config::Config;
use orewyn::instance::{Instance, WorldProviders};
use orewyn::tools::testclient::{LoginOutcome, TestClient};

async fn start(world: &Path, generator: Option<Arc<common::flat::Flat>>) -> Instance {
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");
    let gen_line = if generator.is_some() {
        "generator = \"test:flat\"\n"
    } else {
        ""
    };
    let text = format!(
        "bind = \"127.0.0.1\"\nport = 0\nonline-mode = false\ndata-dir = {data:?}\n\
         [worlds]\nview-distance = 2\n\
         [worlds.\"orewyn:world\"]\n{gen_line}storage = \"vanilla:anvil\"\npath = {:?}\n",
        world.display()
    );
    let config = Config::from_toml(&text).expect("test config");
    let mut providers = WorldProviders::default();
    if let Some(g) = generator {
        providers = providers.generator("test:flat", g);
    }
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
async fn saved_chunks_come_back_after_a_restart_and_the_generator_is_not_asked() {
    common::logs::capture();
    let dir = tempfile::tempdir().unwrap();
    let world = dir.path().join("world");
    let flat = common::flat::flat();
    let instance = start(&world, Some(Arc::clone(&flat))).await;
    let mut client = joined(&instance).await;
    let got = client
        .wait_for_chunks(25, Duration::from_secs(30))
        .await
        .unwrap();
    assert!(got, "{:#?}", common::logs::lines());
    drop(client);
    instance.shutdown().await;
    assert!(
        world.join("level.dat").exists(),
        "the seed and spawn are kept"
    );
    assert!(
        world
            .join("dimensions/minecraft/overworld/region/r.0.0.mca")
            .exists(),
        "the chunks are saved at shutdown"
    );

    // A generator that gives other blocks: what the client sees must still be what was saved.
    let other = Arc::new(common::flat::Flat {
        bedrock: flat.stone,
        stone: flat.bedrock,
        glowstone: flat.glowstone,
    });
    let instance = start(&world, Some(other)).await;
    let mut client = joined(&instance).await;
    let got = client
        .wait_for_chunks(25, Duration::from_secs(30))
        .await
        .unwrap();
    assert!(got, "{:#?}", common::logs::lines());
    let reg = common::flat::registry();
    let id = |n: &str| reg.state_id(n, &[]);
    assert_eq!(client.block_at(5, -64, 5), id("minecraft:bedrock"));
    assert_eq!(client.block_at(5, 0, 5), id("minecraft:stone"));
    instance.shutdown().await;
}
