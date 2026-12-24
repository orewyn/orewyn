//! An End world (milestone 0.1.2): the dimension type that the client gets and its chunks.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use std::time::{Duration, Instant};

use orewyn::tools::testclient::protocol::generated::types::{EntityDataValue, ItemStack};

use crate::common;

use common::building::registry_id;
use common::dimensions::{chunks, start};
use common::worlds::{entity_kind, join, seen};

#[tokio::test]
async fn a_client_in_an_end_world_gets_its_dimension_type() {
    let worlds = "[worlds.\"orewyn:end\"]\ntype = \"minecraft:the_end\"\ngenerator = \"test:flat\"\nspawn = [0.5, 128.0, 0.5]\n";
    let instance = start(worlds).await.expect("instance starts");
    let (mut client, joined) = join(&instance, "Ann").await;
    assert_eq!(joined.dimension, "orewyn:end");
    chunks(&mut client).await;
    assert_eq!(client.dimension_type(), "minecraft:the_end");
    let reg = common::flat::registry();
    let id = |n: &str| reg.state_id(n, &[]);
    assert_eq!(client.block_at(5, 0, 5), id("minecraft:bedrock"));
    assert_eq!(client.block_at(5, -1, 5), None, "nothing below y 0");
    assert_eq!(client.block_at(5, 256, 5), None, "256 blocks high");
    instance.shutdown().await;
}

/// The parity plan's refusal: a generator that cannot fill the End stops the start.
#[tokio::test]
async fn a_generator_that_cannot_fill_the_end_stops_the_start() {
    let worlds = "[worlds.\"orewyn:end\"]\ntype = \"minecraft:the_end\"\ngenerator = \"vanilla:overworld\"\n";
    let Err(e) = start(worlds).await else {
        panic!("the instance must not start");
    };
    assert!(
        e.contains("orewyn:end") && e.contains("supports only minecraft:overworld"),
        "{e}"
    );
}

#[tokio::test]
async fn the_nether_generator_cannot_fill_the_end() {
    let worlds =
        "[worlds.\"orewyn:end\"]\ntype = \"minecraft:the_end\"\ngenerator = \"vanilla:nether\"\n";
    let Err(e) = start(worlds).await else {
        panic!("the instance must not start");
    };
    assert!(
        e.contains("orewyn:end") && e.contains("supports only minecraft:the_nether"),
        "{e}"
    );
}

/// `vanilla:end` makes the main island around the middle: End stone, air above the noise and
/// below the island, and the obsidian spikes around it.
#[tokio::test]
async fn a_client_in_a_vanilla_end_sees_the_main_island() {
    let worlds = "[worlds.\"orewyn:end\"]\ntype = \"minecraft:the_end\"\ngenerator = \"vanilla:end\"\nspawn = [0.5, 100.0, 0.5]\n";
    let instance = start(worlds).await.expect("instance starts");
    let (mut client, _) = join(&instance, "Ann").await;
    chunks(&mut client).await;
    assert_eq!(client.dimension_type(), "minecraft:the_end");
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla/26.4.1");
    let report = std::fs::read_to_string(format!("{data}/reports/blocks.json")).unwrap();
    let blocks = orewyn_shared::world::BlockRegistry::from_report(&report).unwrap();
    let id = |n: &str| blocks.state_id(n, &[]);
    let stone = id("minecraft:end_stone");
    assert!((0..128).any(|y| client.block_at(0, y, 0) == stone));
    assert_eq!(client.block_at(0, 0, 0), id("minecraft:air"));
    assert_eq!(client.block_at(0, 200, 0), id("minecraft:air"));
    // The ten spikes stand 42 blocks from the middle, the first of them due east.
    let obsidian = id("minecraft:obsidian");
    assert!((0..128).any(|y| client.block_at(42, y, 0) == obsidian));
    instance.shutdown().await;
}

/// The frame of an end city ship as vanilla 26.4.1 saved it with seed 12345: `block_pos` and
/// `Facing` 4 (west), with one elytra in it.
const BLOCK: [f64; 3] = [-1479.0, 141.0, 137.0];
const WEST: i32 = 4;
/// The entity data index of the stack of a frame.
const FRAME_ITEM: u8 = 9;

#[tokio::test]
async fn an_end_city_ship_holds_the_elytra_where_vanilla_hangs_it() {
    let [x, y, z] = BLOCK;
    let worlds = format!(
        "[worlds.\"orewyn:end\"]\ntype = \"minecraft:the_end\"\n\
         seed = \"12345\"\ngame-mode = \"creative\"\ngenerator = \"vanilla:end\"\n\
         spawn = [{x}, {y}, {z}]\n"
    );
    let instance = start(&worlds).await.unwrap();
    // The entities arrive with their chunks, so nothing may wait for the chunks and skip them.
    let (mut client, _) = join(&instance, "Ann").await;
    let frame = entity_kind("item_frame");
    let deadline = Instant::now() + Duration::from_mins(3);
    let shown = loop {
        assert!(Instant::now() < deadline, "no item frame at {x} {y} {z}");
        seen(&mut client, 500).await;
        if let Some(found) = client.entities().find(|e| e.kind == frame) {
            break found.clone();
        }
    };
    assert_eq!(shown.position, (x, y, z));
    assert_eq!(shown.data, WEST);
    let elytra = registry_id("item", "elytra");
    let Some(EntityDataValue::ItemStack { value: stack }) = shown.metadata.get(&FRAME_ITEM) else {
        panic!("an empty frame: {shown:?}");
    };
    let ItemStack::Stack { count, item, .. } = stack else {
        panic!("an empty frame: {shown:?}");
    };
    assert_eq!((count.0, item.0), (1, elytra));
    instance.shutdown().await;
}
