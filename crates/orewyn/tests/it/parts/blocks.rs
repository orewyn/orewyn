//! What blocks no longer do by themselves: growth, ageing copper and the honey of hives.

use crate::common::scene;
use orewyn::instance::Instance;
use orewyn::tools::testclient::TestClient;
use orewyn::tools::testclient::protocol::generated::types::BlockFace;

use super::off;
use crate::common;
use common::building::{HOTBAR, item, joined, passes, seen_until_ack, state, state_of, world};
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
