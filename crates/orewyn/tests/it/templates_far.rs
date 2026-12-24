//! Temporary worlds that a plugin writes into before anyone is there: what a client sees.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::common;

use common::flat::registry;
use common::plugins;
use common::templates::{expect, other};
use common::worlds::join;
use orewyn::instance::{Instance, WorldProviders};

#[tokio::test]
async fn a_plugin_writes_far_chunks_of_temporary_worlds_before_anyone_is_there() {
    common::logs::capture();
    let dir = plugins::package_of("orewyn_test_templates")
        .set("test:templates", "worlds = [\"orewyn:lobby\"]")
        .settings("test:templates", "far = \"yes\"");
    let config = plugins::config(
        &dir,
        "[worlds]\ndefault = \"orewyn:lobby\"\nview-distance = 2\n[worlds.\"orewyn:lobby\"]\ngenerator = \"test:other\"\n",
    );
    let providers = WorldProviders::default().generator("test:other", other());
    let instance = Instance::start_full(&config, Vec::new(), None, &providers)
        .await
        .unwrap();
    // The first player makes the worlds, the second makes the plugin write into them.
    let (_ann, _) = join(&instance, "Ann").await;
    let (_bob, _) = join(&instance, "Bob").await;

    let (mut cat, _) = join(&instance, "Cat").await;
    expect(&mut cat, [4000, 70, 1], "minecraft:gold_block").await;
    assert_eq!(
        cat.block_at(4000, 10, 1),
        registry().state_id("minecraft:air", &[])
    );
    let (mut dan, _) = join(&instance, "Dan").await;
    expect(&mut dan, [4000, 70, 1], "minecraft:gold_block").await;
    expect(&mut dan, [4000, 10, 1], "minecraft:bedrock").await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_builds_in_a_void_world_of_an_instance_with_only_void_worlds() {
    common::logs::capture();
    let dir = plugins::package_of("orewyn_test_templates")
        .set("test:templates", "worlds = [\"orewyn:lobby\"]")
        .settings("test:templates", "void = \"yes\"");
    let config = plugins::config(
        &dir,
        "[worlds]\ndefault = \"orewyn:lobby\"\nview-distance = 2\n[worlds.\"orewyn:lobby\"]\n",
    );
    let instance = Instance::start_full(&config, Vec::new(), None, &WorldProviders::default())
        .await
        .unwrap();
    let (mut ann, _) = join(&instance, "Ann").await;
    expect(&mut ann, [1, 70, 1], "minecraft:gold_block").await;
    instance.shutdown().await;
}
