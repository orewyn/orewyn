//! What a hand gets from the dragon egg, a beehive and a copper golem statue: what a client sees.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use std::time::Duration;

use crate::common;

use common::building::{HOTBAR, assert_blocks, dig, item, joined, start, state_of, world};
use common::worlds::{entity_kind, seen};
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::{BlockFace, PlayerActionKind};
use orewyn::tools::testclient::{Other, Seen, TestClient};

/// The block beside the player, on the floor.
const AT: [i32; 3] = [2, 63, 0];
/// The level event of the dragon egg's trail.
const TRAIL: i32 = 2015;

async fn with_block(mode: &str, block: &str) -> (Instance, TestClient) {
    let instance = start(&world(mode, 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command(&format!("setblock 2 63 0 {block}"));
    ann.others_for(Duration::from_millis(500)).await.unwrap();
    (instance, ann)
}

/// Uses `name` on the block and returns the kinds of the entities that appear.
async fn use_on_block(ann: &mut TestClient, name: &str) -> Vec<i32> {
    ann.set_creative_slot(HOTBAR, item(name)).await.unwrap();
    ann.use_item_on(AT, BlockFace::Up, 1).await.unwrap();
    let got = ann.others_for(Duration::from_millis(1_500)).await.unwrap();
    got.iter()
        .filter_map(|o| match o {
            Other::Spawned { kind, .. } => Some(*kind),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn a_punched_dragon_egg_jumps_away() {
    let (instance, mut ann) = with_block("survival", "dragon_egg").await;
    assert_blocks(&ann, &[(AT, state_of("dragon_egg"))]);
    dig(&mut ann, PlayerActionKind::StartDestroyBlock, AT, 1).await;
    let got = seen(&mut ann, 1_000).await;
    let trail = |s: &Seen| matches!(s, Seen::LevelEvent(TRAIL, (2, 63, 0), ..));
    assert!(got.iter().any(trail), "{got:?}");
    assert_blocks(&ann, &[(AT, state_of("air"))]);
    instance.shutdown().await;
}

#[tokio::test]
async fn shears_take_honeycomb_from_a_full_beehive() {
    let (instance, mut ann) = with_block("creative", "beehive[honey_level=5]").await;
    let spawned = use_on_block(&mut ann, "shears").await;
    let combs = spawned.iter().filter(|k| **k == entity_kind("item"));
    assert_eq!(combs.count(), 3, "{spawned:?}");
    let empty = state_of("beehive[facing=north,honey_level=0]");
    assert_blocks(&ann, &[(AT, empty)]);
    instance.shutdown().await;
}

#[tokio::test]
async fn an_axe_wakes_the_golem_of_a_copper_statue() {
    let (instance, mut ann) = with_block("creative", "copper_golem_statue").await;
    let spawned = use_on_block(&mut ann, "iron_axe").await;
    assert_eq!(spawned, [entity_kind("copper_golem")]);
    assert_blocks(&ann, &[(AT, state_of("air"))]);
    instance.shutdown().await;
}

#[tokio::test]
async fn pouring_powder_snow_leaves_the_empty_bucket() {
    let (instance, mut ann) = with_block("creative", "stone").await;
    ann.set_creative_slot(HOTBAR, item("powder_snow_bucket"))
        .await
        .unwrap();
    seen(&mut ann, 300).await;
    instance.command("gamemode survival Ann");
    seen(&mut ann, 300).await;
    ann.use_item_on(AT, BlockFace::Up, 1).await.unwrap();
    let got = seen(&mut ann, 800).await;
    let inventory = got.iter().rev().find_map(|e| match e {
        Seen::Screen(s) if s.window == 0 => Some(s),
        _ => None,
    });
    let held = inventory.and_then(|s| s.at(36)).map(|s| s.item);
    assert_eq!(held, Some(item("bucket")), "{got:?}");
    assert_blocks(
        &ann,
        &[([AT[0], AT[1] + 1, AT[2]], state_of("powder_snow"))],
    );
    instance.shutdown().await;
}
