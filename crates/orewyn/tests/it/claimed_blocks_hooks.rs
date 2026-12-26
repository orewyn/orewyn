//! The other hooks of claimed blocks: `test:crops` answers each with a block of its own above
//! the claimed one, which a client sees
//! ([ADR-0561](../../../../docs/adr/ADR-0561-plugins-give-blocks-their-behaviour.md)).

use orewyn::instance::Instance;
use orewyn::tools::testclient::TestClient;

use crate::common::building::{
    assert_blocks, joined, passes, place, start_plugins, state_of, world,
};
use crate::common::logs;
use crate::common::plugins::{Dir, stage};

/// Where the claimed block goes, and the blocks above and beside it.
const AT: [i32; 3] = [2, 63, 3];
const ABOVE: [i32; 3] = [2, 64, 3];

/// An instance in which `test:crops` claims `hooks` of `block`, with a client in it.
async fn start(block: &str, hooks: &str) -> (Dir, Instance, TestClient) {
    logs::capture();
    let manifest = format!(
        "id = \"test:crops\"\nversion = \"1.0.0\"\n\
         [permissions]\nrequest = [\"host:blocks/behaviour\", \"host:blocks/read\", \"host:blocks/write\", \"host:log/write\"]\n\
         [blocks]\n\"minecraft:{block}\" = [{hooks}]\n\
         [events.\"orewyn:block/grow\"]\nsets = [\"cancel\"]\n"
    );
    let dir = stage(&[("orewyn_test_crops", &[manifest])]);
    let extra = format!(
        "{}[tick]\nrandom-tick-speed = 4096\n",
        world("creative", 0.5, None)
    );
    let instance = start_plugins(&dir, &extra).await;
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

#[tokio::test]
async fn a_change_with_a_cause_raises_its_event_which_cancels_it() {
    let (_dir, instance, mut ann) = start("sponge", "\"use\"").await;
    set(&instance, AT, "sponge");
    set(&instance, [3, 63, 3], "stone");
    passes(&mut ann, AT, "sponge").await;
    // Refused by the handler of `orewyn:block/grow`.
    place(&mut ann, "feather", AT, 1).await;
    place(&mut ann, "paper", AT, 2).await;
    passes(&mut ann, ABOVE, "sea_lantern").await;
    assert_blocks(&ann, &[([3, 63, 3], state_of("stone"))]);
    // Nobody watches `orewyn:block/form`, so the block is there at once.
    place(&mut ann, "brick", AT, 3).await;
    passes(&mut ann, ABOVE, "bricks").await;
    let log = format!("{:?}", logs::lines());
    assert!(log.contains("sea_lantern at once: false"), "{log}");
    assert!(log.contains("bricks at once: true"), "{log}");
    instance.shutdown().await;
}

#[tokio::test]
async fn bone_meal_of_a_hand_reaches_the_plugin_that_claims_it() {
    let (_dir, instance, mut ann) = start("sponge", "\"bone-meal\"").await;
    set(&instance, AT, "sponge");
    passes(&mut ann, AT, "sponge").await;
    place(&mut ann, "bone_meal", AT, 1).await;
    passes(&mut ann, ABOVE, "copper_block").await;
    instance.shutdown().await;
}

#[tokio::test]
async fn bone_meal_of_a_dispenser_reaches_the_plugin_that_claims_it() {
    let (_dir, instance, mut ann) = start("sponge", "\"bone-meal\"").await;
    set(&instance, AT, "sponge");
    instance.command(
        "setblock 1 63 3 dispenser[facing=east]{Items:[{Slot:0b,id:\"minecraft:bone_meal\",count:1}]}",
    );
    set(&instance, [0, 63, 3], "redstone_block");
    passes(&mut ann, ABOVE, "copper_block").await;
    instance.shutdown().await;
}

#[tokio::test]
async fn bone_meal_of_a_plugin_reaches_the_plugin_that_claims_it() {
    let (_dir, instance, mut ann) = start("sponge", "\"use\", \"bone-meal\"").await;
    set(&instance, AT, "sponge");
    passes(&mut ann, AT, "sponge").await;
    place(&mut ann, "emerald", AT, 1).await;
    passes(&mut ann, ABOVE, "copper_block").await;
    instance.shutdown().await;
}
