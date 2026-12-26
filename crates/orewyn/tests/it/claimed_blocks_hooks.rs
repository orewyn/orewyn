//! The other hooks of claimed blocks: `test:crops` answers each with a block of its own above
//! the claimed one, which a client sees
//! ([ADR i1532](../../../../docs/adr/i1532-plugins-give-blocks-their-behaviour.md)).

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use orewyn::instance::Instance;
use orewyn::tools::testclient::TestClient;

use crate::common::building::{joined, passes, place, providers, world};
use crate::common::logs;
use crate::common::plugins::{Dir, config, stage};

/// Where the claimed block goes, and the blocks above and beside it.
const AT: [i32; 3] = [2, 63, 3];
const ABOVE: [i32; 3] = [2, 64, 3];

/// An instance in which `test:crops` claims `hooks` of `block`, with a client in it.
async fn start(block: &str, hooks: &str) -> (Dir, Instance, TestClient) {
    logs::capture();
    let manifest = format!(
        "id = \"test:crops\"\nversion = \"1.0.0\"\nkind = \"extension\"\n\
         [permissions]\nrequest = [\"host:blocks/behaviour\", \"host:blocks/read\", \"host:log/write\"]\n\
         [blocks]\n\"minecraft:{block}\" = [{hooks}]\n"
    );
    let dir = stage(&[("orewyn_test_crops", &[manifest])]);
    let extra = format!(
        "{}[tick]\nrandom-tick-speed = 4096\n",
        world("creative", 0.5, None)
    );
    let config = config(&dir, &extra);
    let instance = Instance::start_full(&config, Vec::new(), None, &providers("stone"))
        .await
        .expect("instance starts");
    let client = joined(&instance, "Ann").await;
    (dir, instance, client)
}

fn set(instance: &Instance, [x, y, z]: [i32; 3], block: &str) {
    instance.command(&format!("setblock {x} {y} {z} {block}"));
}

#[tokio::test]
async fn a_claimed_block_gets_the_tick_that_its_plugin_scheduled() {
    let (_dir, instance, mut ann) = start("sponge", "\"random-tick\", \"scheduled-tick\"").await;
    set(&instance, AT, "sponge");
    passes(&mut ann, ABOVE, "gold_block").await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_claimed_block_hears_of_a_changed_neighbour() {
    let (_dir, instance, mut ann) = start("sponge", "\"neighbour-change\"").await;
    set(&instance, AT, "sponge");
    set(&instance, [3, 63, 3], "stone");
    passes(&mut ann, ABOVE, "iron_block").await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_claimed_block_is_told_to_take_its_shape() {
    let (_dir, instance, mut ann) = start("sponge", "\"shape\"").await;
    set(&instance, AT, "sponge");
    set(&instance, [3, 63, 3], "stone");
    passes(&mut ann, ABOVE, "diamond_block").await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_claimed_block_hears_that_it_was_placed() {
    let (_dir, instance, mut ann) = start("sponge", "\"placing\"").await;
    set(&instance, AT, "sponge");
    passes(&mut ann, ABOVE, "emerald_block").await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_claimed_block_hears_that_it_was_removed() {
    let (_dir, instance, mut ann) = start("sponge", "\"removing\"").await;
    set(&instance, AT, "sponge");
    passes(&mut ann, AT, "sponge").await;
    set(&instance, AT, "air");
    passes(&mut ann, ABOVE, "lapis_block").await;
    instance.shutdown().await;
}

#[tokio::test]
async fn an_entity_in_a_claimed_block_is_seen() {
    let (_dir, instance, mut ann) = start("cobweb", "\"entity-contact\"").await;
    instance.command("tp Ann 2.5 63 3.5");
    set(&instance, AT, "cobweb");
    passes(&mut ann, ABOVE, "redstone_block").await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_use_of_a_claimed_block_raises_a_block_event_in_the_same_tick() {
    let (_dir, instance, mut ann) = start("sponge", "\"use\", \"block-event\"").await;
    set(&instance, AT, "sponge");
    passes(&mut ann, AT, "sponge").await;
    place(&mut ann, "honeycomb", AT, 1).await;
    passes(&mut ann, ABOVE, "coal_block").await;
    place(&mut ann, "stick", AT, 2).await;
    passes(&mut ann, AT, "air").await;
    instance.shutdown().await;
}
