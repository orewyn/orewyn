//! `vanilla:anvil`: the light of a chunk that vanilla saved reaches the client.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use crate::common;

use std::path::Path;
use std::time::Duration;

use orewyn::instance::{Instance, WorldProviders};
use orewyn::config::Config;
use orewyn::storage::anvil::{Compression, WorldFolder};
use orewyn::tools::testclient::protocol::{Nbt, NbtCompound, NbtList};
use orewyn::tools::testclient::{LoginOutcome, TestClient};

async fn start(world: &Path) -> Instance {
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");
    let text = format!(
        "bind = \"127.0.0.1\"\nport = 0\nonline-mode = false\ndata-dir = {data:?}\n\
         [worlds]\nview-distance = 2\n\
         [worlds.\"orewyn:world\"]\ngenerator = \"test:flat\"\nstorage = \"vanilla:anvil\"\npath = {:?}\n",
        world.display()
    );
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
    assert!(
        client
            .wait_for_chunks(25, Duration::from_secs(30))
            .await
            .unwrap(),
        "{:#?}",
        common::logs::lines()
    );
    client
}

/// The chunk as vanilla stores open sky: no light arrays in the chunk sections above Y 0.
fn without_high_light(chunk: &NbtCompound) -> NbtCompound {
    chunk.iter().fold(NbtCompound::new(), |out, (key, value)| {
        let (Nbt::List(list), "sections") = (value, key) else {
            return out.with(key, value.clone());
        };
        let sections = list.items().iter().map(|item| {
            let section = item.as_compound().expect("a chunk section");
            let high = matches!(section.get("Y"), Some(Nbt::Byte(y)) if *y > 0);
            let kept = section
                .iter()
                .filter(|(k, _)| !(high && (*k == "SkyLight" || *k == "BlockLight")));
            Nbt::Compound(kept.fold(NbtCompound::new(), |c, (k, v)| c.with(k, v.clone())))
        });
        let sections = NbtList::new(sections.collect()).expect("one tag type");
        out.with(key, Nbt::List(sections))
    })
}

#[tokio::test]
async fn open_sky_that_a_save_leaves_out_reaches_the_client_as_full_sky_light() {
    common::logs::capture();
    let dir = tempfile::tempdir().unwrap();
    let world = dir.path().join("world");
    let instance = start(&world).await;
    drop(joined(&instance).await);
    instance.shutdown().await;

    let mut regions = WorldFolder::new(&world)
        .dimension("minecraft:overworld", false)
        .unwrap();
    for (x, z) in regions.chunks().unwrap() {
        let chunk = regions.read_nbt(x, z).unwrap().expect("a stored chunk");
        let mut bytes = Vec::new();
        without_high_light(&chunk).encode_named("", &mut bytes);
        regions
            .write_chunk(x, z, &bytes, Compression::Zlib, 0)
            .unwrap();
    }
    drop(regions);

    let instance = start(&world).await;
    let client = joined(&instance).await;
    assert_eq!(client.light_at(true, 5, 200, 5), Some(15));
    assert_eq!(client.light_at(false, 5, 200, 5), Some(0));
    instance.shutdown().await;
}
