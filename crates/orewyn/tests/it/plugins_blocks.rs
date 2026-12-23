//! `host:blocks`: a plugin reads the blocks, biomes and heights of loaded chunks (milestone 0.1.0)
//! and sets blocks in bounded batches (milestone 0.2.1).

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use crate::common;

use common::clients::only;
use common::plugins;
use common::worlds::{join, seen};
use orewyn::{Instance, WorldProviders};
use orewyn_config::Config;
use orewyn_testclient::Seen;

const WORLDS: &str =
    "[worlds]\nview-distance = 2\n[worlds.\"orewyn:world\"]\ngenerator = \"test:flat\"\n";

#[tokio::test]
async fn a_plugin_reads_blocks_heights_and_biomes_of_loaded_chunks() {
    let dir = only("test:blocks", "");
    let text = plugins::config_text(&dir, WORLDS);
    let config = Config::from_toml(&text).expect("test config");
    let providers = WorldProviders::default().generator("test:flat", common::flat::flat());
    let instance = Instance::start_full(&config, Vec::new(), None, &providers)
        .await
        .expect("instance starts");
    let (mut client, _) = join(&instance, "Ann").await;
    let said: Vec<String> = seen(&mut client, 3000)
        .await
        .into_iter()
        .filter_map(|s| match s {
            Seen::Message(m) => Some(m),
            _ => None,
        })
        .collect();
    assert_eq!(
        said,
        [
            "floor Some(\"minecraft:bedrock\")",
            "stone at 0: true",
            "far Some(None)",
            "height Some(Some(63))",
            "biomes 1",
            "bad true",
            "wrote true, over the limit: Some(Error { message: \"a plugin writes at most 32768 blocks in one \
             tick; 1 wait and 32768 more were asked\" })",
        ]
    );
    let air = common::flat::registry().state_id("minecraft:air", &[]);
    assert_eq!(client.block_at(5, 62, 5), air);
    instance.shutdown().await;
}
