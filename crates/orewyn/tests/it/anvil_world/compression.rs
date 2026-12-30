//! `worlds.region-file-compression` says how the chunks in the region files are compressed.

use std::path::Path;

use orewyn::config::Config;
use orewyn::instance::{Instance, WorldProviders};

use crate::common;
use crate::common::building::joined;
use crate::common::clock::count_ticks;

async fn start(world: &Path, compression: &str) -> Instance {
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");
    let text = format!(
        "bind = \"127.0.0.1\"\nport = 0\nonline-mode = false\ndata-dir = {data:?}\n\
         [worlds]\nview-distance = 2\nregion-file-compression = \"{compression}\"\n\
         [worlds.\"orewyn:world\"]\ngenerator = \"test:flat\"\nstorage = \"vanilla:anvil\"\n\
         path = {:?}\n",
        world.display()
    );
    let config = Config::from_toml(&text).expect("test config");
    let providers = WorldProviders::default().generator("test:flat", common::flat::flat());
    Instance::start_full(&config, Vec::new(), None, &providers)
        .await
        .inspect(count_ticks)
        .expect("instance starts")
}

/// The type byte of the first chunk in a region file.
fn stored_type(region: &Path) -> u8 {
    let bytes = std::fs::read(region).expect("a region file");
    let sector = bytes[..4096]
        .as_chunks::<4>()
        .0
        .iter()
        .map(|&[high, middle, low, _]| u32::from_be_bytes([0, high, middle, low]) as usize)
        .find(|sector| *sector != 0)
        .expect("a stored chunk");
    bytes[sector * 4096 + 4]
}

#[tokio::test]
async fn chunks_are_stored_as_the_config_says_and_come_back() {
    common::logs::capture();
    for (compression, id) in [("deflate", 2), ("lz4", 4), ("none", 3)] {
        let dir = tempfile::tempdir().expect("a folder");
        let world = dir.path().join("world");
        let instance = start(&world, compression).await;
        drop(joined(&instance, "Steve").await);
        instance.shutdown().await;
        let region = world.join("dimensions/minecraft/overworld/region/r.0.0.mca");
        assert_eq!(stored_type(&region), id, "{compression}");

        let instance = start(&world, compression).await;
        let client = joined(&instance, "Steve").await;
        let registry = common::flat::registry();
        let stone = registry.state_id("minecraft:stone", &[]);
        assert_eq!(client.block_at(5, 0, 5), stone, "{compression}");
        instance.shutdown().await;
    }
}
