//! What blocks no longer do by themselves: growth, fire spread, ageing copper, portals and
//! the loot of structures.

use crate::common::clock::InGame;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::TestClient;
use orewyn::tools::testclient::protocol::generated::types::BlockFace;

use super::off;
use crate::common;
use crate::loot_chests;
use common::building::{HOTBAR, assert_blocks, item, joined, place, start, state, state_of, world};
use common::portals;
use common::worlds::seen;

/// A creative player on stone, with `part` off and the random ticks as fast as they go.
async fn fast_ticks(part: &str) -> (Instance, TestClient) {
    let config = format!("{}{}", world("creative", 0.5, None), off(&[part]));
    let instance = start(&config, "stone").await;
    let ann = joined(&instance, "Ann").await;
    instance.command("gamerule random_tick_speed 4096");
    (instance, ann)
}

#[tokio::test]
async fn without_growth_wheat_stays_young_even_with_bone_meal() {
    let (instance, mut ann) = fast_ticks("vanilla:growth").await;
    instance.command("setblock 2 62 0 farmland");
    instance.command("setblock 2 63 0 wheat");
    seen(&mut ann, 500).await;
    ann.set_creative_slot(HOTBAR, item("bone_meal"))
        .await
        .unwrap();
    ann.use_item_on([2, 63, 0], BlockFace::Up, 1).await.unwrap();
    seen(&mut ann, 3_000).await;
    assert_blocks(&ann, &[([2, 63, 0], state_of("wheat[age=0]"))]);
    instance.shutdown().await;
}

#[tokio::test]
async fn without_fire_spread_wool_does_not_burn() {
    let (instance, mut ann) = fast_ticks("vanilla:fire").await;
    // Lava under wool sets it alight within a tick or two at this speed.
    instance.command("setblock 3 62 3 lava");
    instance.command("setblock 3 64 3 white_wool");
    // Fire beside wool on netherrack burns for ever.
    place(&mut ann, "netherrack", [0, 62, 3], 1).await;
    instance.command("setblock 1 63 3 white_wool");
    instance.command("setblock 0 64 3 fire");
    seen(&mut ann, 15_000).await;
    assert_blocks(
        &ann,
        &[
            ([3, 63, 3], state("air")),
            ([3, 64, 3], state("white_wool")),
            ([1, 63, 3], state("white_wool")),
        ],
    );
    assert_ne!(ann.block_at(0, 64, 3), state("air"), "the fire went out");
    instance.shutdown().await;
}

#[tokio::test]
async fn without_ageing_copper_stays_bright() {
    let (instance, mut ann) = fast_ticks("vanilla:copper").await;
    instance.command("setblock 2 63 0 copper_block");
    seen(&mut ann, 5_000).await;
    assert_blocks(&ann, &[([2, 63, 0], state("copper_block"))]);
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
    seen(&mut ann, 1_500).await;
    for at in portals::INSIDE.iter().skip(1) {
        assert_blocks(&ann, &[(*at, state("air"))]);
    }
    assert_blocks(&ann, &[([1, 64, 3], state_of("fire"))]);
    instance.shutdown().await;
}

#[tokio::test]
async fn without_loot_a_chest_of_a_structure_is_empty() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world");
    let instance = loot_chests::start_with(&path, &off(&["vanilla:loot"])).await;
    let mut ann = loot_chests::open(&instance).await;
    ann.client
        .seen_in(Duration::from_millis(500))
        .await
        .unwrap();
    assert!((0..27).all(|slot| ann.screen().at(slot).is_none()));
    instance.shutdown().await;
}

#[tokio::test]
async fn without_hives_shears_take_no_honeycomb() {
    let config = format!(
        "{}{}",
        world("creative", 0.5, None),
        off(&["vanilla:hives"])
    );
    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("setblock 2 63 0 beehive[honey_level=5]");
    seen(&mut ann, 500).await;
    ann.set_creative_slot(HOTBAR, item("shears")).await.unwrap();
    ann.use_item_on([2, 63, 0], BlockFace::Up, 1).await.unwrap();
    seen(&mut ann, 1_500).await;
    let full = state_of("beehive[facing=north,honey_level=5]");
    assert_blocks(&ann, &[([2, 63, 0], full)]);
    instance.shutdown().await;
}
