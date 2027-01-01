//! What blocks no longer do by themselves: growth, ageing copper, portals and
//! the loot of structures.

use crate::common::scene;
use orewyn::instance::Instance;
use orewyn::tools::testclient::TestClient;
use orewyn::tools::testclient::protocol::generated::types::BlockFace;

use super::off;
use crate::common;
use crate::loot_chests;
use common::building::{HOTBAR, item, joined, passes, seen_until_ack, state, state_of, world};
use common::portals;
use common::worlds::{seen, stays};

/// A creative player on stone, with `part` off and the random ticks as fast as they go.
async fn fast_ticks(part: &str) -> (Instance, TestClient) {
    let config = format!("{}{}", world("creative", 0.5, None), off(&[part]));
    let instance = scene::start(&config, "stone").await;
    let ann = joined(&instance, "Ann").await;
    scene::gamerule(&instance, "random_tick_speed", 4096);
    (instance, ann)
}

#[tokio::test]
async fn without_growth_wheat_stays_young_even_with_bone_meal() {
    let (instance, mut ann) = fast_ticks("vanilla:growth").await;
    scene::block(&instance, [2, 62, 0], "farmland");
    scene::block(&instance, [2, 63, 0], "wheat");
    passes(&mut ann, [2, 63, 0], "wheat[age=0]").await;
    ann.set_creative_slot(HOTBAR, item("bone_meal"))
        .await
        .unwrap();
    ann.use_item_on([2, 63, 0], BlockFace::Up, 1).await.unwrap();
    seen_until_ack(&mut ann, 1).await;
    let young = |c: &TestClient| c.block_at(2, 63, 0) == state_of("wheat[age=0]");
    stays(&mut ann, 3_000, young).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn without_ageing_copper_stays_bright() {
    let (instance, mut ann) = fast_ticks("vanilla:copper").await;
    scene::block(&instance, [2, 63, 0], "copper_block");
    passes(&mut ann, [2, 63, 0], "copper_block").await;
    let bright = |c: &TestClient| c.block_at(2, 63, 0) == state("copper_block");
    stays(&mut ann, 5_000, bright).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn without_portals_a_fire_in_a_frame_lights_none() {
    let dir = tempfile::tempdir().unwrap();
    let text = format!(
        "{}{}",
        portals::worlds(dir.path(), "creative"),
        off(&["vanilla:portals"])
    );
    let config = common::building::plain(&text);
    let instance = portals::start(&config).await;
    let mut ann = joined(&instance, "Ann").await;
    portals::build_frame(&mut ann).await;
    portals::click(&mut ann, "stick", [1, 63, 3], BlockFace::Up).await;
    passes(&mut ann, [1, 64, 3], "fire").await;
    let unlit = |c: &TestClient| {
        let inside = portals::INSIDE.iter().skip(1);
        let mut empty = inside.map(|&[x, y, z]| c.block_at(x, y, z) == state("air"));
        empty.all(|air| air) && c.block_at(1, 64, 3) == state_of("fire")
    };
    stays(&mut ann, 1_500, unlit).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn without_loot_a_chest_of_a_structure_is_empty() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world");
    let instance = loot_chests::start_with(&path, &off(&["vanilla:loot"])).await;
    let mut ann = loot_chests::open(&instance).await;
    ann.until(|p| p.open.is_some()).await;
    ann.stays(500, |p| (0..27).all(|slot| p.screen().at(slot).is_none()))
        .await;
    instance.shutdown().await;
}

#[tokio::test]
async fn without_hives_shears_take_no_honeycomb() {
    let config = format!(
        "{}{}",
        world("creative", 0.5, None),
        off(&["vanilla:hives"])
    );
    let instance = scene::start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    scene::block(&instance, [2, 63, 0], "beehive[honey_level=5]");
    seen(&mut ann, 500).await;
    ann.set_creative_slot(HOTBAR, item("shears")).await.unwrap();
    ann.use_item_on([2, 63, 0], BlockFace::Up, 1).await.unwrap();
    seen_until_ack(&mut ann, 1).await;
    let full =
        |c: &TestClient| c.block_at(2, 63, 0) == state_of("beehive[facing=north,honey_level=5]");
    stays(&mut ann, 1_500, full).await;
    instance.shutdown().await;
}
