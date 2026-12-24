//! `host:registry`: a plugin reads tags, properties and right tools of blocks and items, and
//! changes a property of a block state.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use crate::common;

use common::plugins;
use common::worlds::{join, seen};
use orewyn::config::Config;
use orewyn::instance::Instance;
use orewyn::tools::testclient::Seen;

#[tokio::test]
async fn a_plugin_reads_the_facts_of_blocks_and_items() {
    let dir = plugins::package_of("orewyn_test_facts");
    let text = plugins::config_text(&dir, "");
    let config = Config::from_toml(&text).expect("test config");
    let instance = Instance::start(&config).await.expect("instance starts");
    let (mut client, _) = join(&instance, "Ann").await;
    let said: Vec<String> = seen(&mut client, 1000)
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
            "minecraft:oak_stairs[facing=south,half=bottom,shape=straight,waterlogged=false]",
            "stone true 1.5 true, glowstone 15",
            "bread 64 Some(5)",
            "logs true true",
            "tool false true",
            "minecraft:stone has no property `facing`",
        ]
    );
    instance.shutdown().await;
}
