//! Honeycomb and an axe on copper in the hand: what a client sees and hears.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use std::time::Duration;

use crate::common;

use common::building::{HOTBAR, assert_blocks, item, joined, start, state_of, world};
use common::inventory::{Player, some};
use common::worlds::seen;
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::BlockFace;
use orewyn::tools::testclient::{Seen, TestClient};

/// The block beside the player, on the floor.
const AT: [i32; 3] = [2, 63, 0];
/// The level events of wax going on and off and of a scrape.
const WAX_ON: i32 = 3003;
const WAX_OFF: i32 = 3004;
const SCRAPE: i32 = 3005;

async fn creative() -> (Instance, TestClient) {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let ann = joined(&instance, "Ann").await;
    (instance, ann)
}

async fn set(instance: &Instance, ann: &mut TestClient, block: &str) {
    instance.command(&format!("setblock 2 63 0 {block}"));
    ann.others_for(Duration::from_millis(500)).await.unwrap();
}

/// Uses `name` on the block and returns what the client sees and hears of it.
async fn use_on(ann: &mut TestClient, name: &str) -> Vec<Seen> {
    ann.set_creative_slot(HOTBAR, item(name)).await.unwrap();
    ann.use_item_on(AT, BlockFace::Up, 1).await.unwrap();
    seen(ann, 700).await
}

/// Asserts the block that is left, and that the client, which has shown the particles of its
/// own use itself, is not sent them.
fn assert_turned(ann: &TestClient, got: &[Seen], block: &str) {
    assert_blocks(ann, &[(AT, state_of(block))]);
    let ours = |s: &Seen| matches!(s, Seen::LevelEvent(WAX_ON | WAX_OFF | SCRAPE, ..));
    assert!(!got.iter().any(ours), "{got:?}");
}

#[tokio::test]
async fn honeycomb_waxes_and_an_axe_takes_off_the_wax_then_a_stage() {
    let (instance, mut ann) = creative().await;
    set(
        &instance,
        &mut ann,
        "exposed_cut_copper_stairs[facing=east]",
    )
    .await;
    let got = use_on(&mut ann, "honeycomb").await;
    let waxed = "waxed_exposed_cut_copper_stairs[facing=east]";
    assert_turned(&ann, &got, waxed);
    let got = use_on(&mut ann, "iron_axe").await;
    assert_turned(&ann, &got, "exposed_cut_copper_stairs[facing=east]");
    let got = use_on(&mut ann, "iron_axe").await;
    assert_turned(&ann, &got, "cut_copper_stairs[facing=east]");
    let got = use_on(&mut ann, "iron_axe").await;
    assert_turned(&ann, &got, "cut_copper_stairs[facing=east]");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_golem_statue_is_waxed_unwaxed_and_scraped() {
    let (instance, mut ann) = creative().await;
    set(&instance, &mut ann, "exposed_copper_golem_statue").await;
    let got = use_on(&mut ann, "honeycomb").await;
    assert_turned(&ann, &got, "waxed_exposed_copper_golem_statue");
    let got = use_on(&mut ann, "iron_axe").await;
    assert_turned(&ann, &got, "exposed_copper_golem_statue");
    let got = use_on(&mut ann, "iron_axe").await;
    assert_turned(&ann, &got, "copper_golem_statue");
    instance.shutdown().await;
}

#[tokio::test]
async fn others_hear_and_see_the_wax_go_on() {
    let (instance, mut ann) = creative().await;
    let mut bob = joined(&instance, "Bob").await;
    set(&instance, &mut ann, "copper_block").await;
    bob.others_for(Duration::from_millis(500)).await.unwrap();
    use_on(&mut ann, "honeycomb").await;
    let got = seen(&mut bob, 700).await;
    let particles = |s: &Seen| matches!(s, Seen::LevelEvent(WAX_ON, (2, 63, 0), ..));
    assert!(got.iter().any(particles), "{got:?}");
    assert!(got.iter().any(|s| matches!(s, Seen::Sound(..))), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_door_and_a_double_chest_change_both_their_halves() {
    let (instance, mut ann) = creative().await;
    set(&instance, &mut ann, "copper_door[half=lower]").await;
    instance.command("setblock 2 64 0 copper_door[half=upper]");
    ann.others_for(Duration::from_millis(500)).await.unwrap();
    // Sneaking, or the click opens the door.
    ann.sneak(true).await.unwrap();
    use_on(&mut ann, "honeycomb").await;
    let upper = ([2, 64, 0], state_of("waxed_copper_door[half=upper]"));
    let lower = (AT, state_of("waxed_copper_door[half=lower]"));
    assert_blocks(&ann, &[lower, upper]);
    instance.command("setblock 2 64 0 air");
    // Strict, or each half is single until the other one is there.
    set(
        &instance,
        &mut ann,
        "copper_chest[facing=north,type=left] strict",
    )
    .await;
    instance.command("setblock 3 63 0 copper_chest[facing=north,type=right] strict");
    ann.others_for(Duration::from_millis(500)).await.unwrap();
    use_on(&mut ann, "honeycomb").await;
    let left = state_of("waxed_copper_chest[facing=north,type=left]");
    let right = state_of("waxed_copper_chest[facing=north,type=right]");
    assert_blocks(&ann, &[(AT, left), ([3, 63, 0], right)]);
    use_on(&mut ann, "iron_axe").await;
    let left = state_of("copper_chest[facing=north,type=left]");
    let right = state_of("copper_chest[facing=north,type=right]");
    assert_blocks(&ann, &[(AT, left), ([3, 63, 0], right)]);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_shield_in_the_other_hand_holds_the_axe_back() {
    let (instance, mut ann) = creative().await;
    set(&instance, &mut ann, "exposed_copper").await;
    ann.set_creative_slot(45, item("shield")).await.unwrap();
    ann.others_for(Duration::from_millis(500)).await.unwrap();
    use_on(&mut ann, "iron_axe").await;
    assert_blocks(&ann, &[(AT, state_of("exposed_copper"))]);
    ann.sneak(true).await.unwrap();
    use_on(&mut ann, "iron_axe").await;
    assert_blocks(&ann, &[(AT, state_of("copper_block"))]);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_waxed_chest_keeps_what_is_in_it() {
    let (instance, ann) = creative().await;
    let mut ann = Player::new(ann);
    let chest = r#"copper_chest{Items:[{Slot:0b,id:"minecraft:diamond",count:3}]}"#;
    instance.command(&format!("setblock 2 63 0 {chest}"));
    ann.wait(500).await;
    ann.client.sneak(true).await.unwrap();
    use_on(&mut ann.client, "honeycomb").await;
    assert_blocks(&ann.client, &[(AT, state_of("waxed_copper_chest"))]);
    ann.client.sneak(false).await.unwrap();
    ann.client.select_slot(8).await.unwrap();
    ann.use_on(AT).await;
    assert_eq!(ann.screen().at(0), some("diamond", 3));
    instance.shutdown().await;
}
