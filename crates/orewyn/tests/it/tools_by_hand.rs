//! Honeycomb, an axe, a hoe and a shovel in the hand: what a client sees and hears.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use std::time::Duration;

use crate::common;

use common::building::{HOTBAR, assert_blocks, item, joined, start, state_of, world};
use common::inventory::{Player, some};
use common::worlds::seen;
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::BlockFace;
use orewyn::tools::testclient::{Dropped, Seen, TestClient};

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
    use_and_wait(ann, BlockFace::Up).await
}

/// Clicks the block and reads until the instance has answered the click, so that a loaded
/// machine cannot make a test look at the block before it changed.
async fn use_and_wait(ann: &mut TestClient, face: BlockFace) -> Vec<Seen> {
    ann.use_item_on(AT, face, 1).await.unwrap();
    let mut got = seen(ann, 700).await;
    while !got.iter().any(|s| matches!(s, Seen::BlockAck(1))) {
        got.extend(seen(ann, 100).await);
    }
    got.extend(seen(ann, 200).await);
    got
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

/// Uses `tool` on `before` and asserts the block that is left, and that another player hears it.
async fn turns(tool: &str, before: &str, after: &str) {
    let (instance, mut ann) = creative().await;
    let mut bob = joined(&instance, "Bob").await;
    set(&instance, &mut ann, before).await;
    bob.others_for(Duration::from_millis(500)).await.unwrap();
    use_on(&mut ann, tool).await;
    assert_blocks(&ann, &[(AT, state_of(after))]);
    let got = seen(&mut bob, 700).await;
    let heard = got.iter().any(|s| matches!(s, Seen::Sound(..)));
    assert_eq!(heard, before != after, "{tool} on {before}: {got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn an_axe_strips_wood_and_keeps_its_axis() {
    turns("iron_axe", "oak_log[axis=x]", "stripped_oak_log[axis=x]").await;
    turns("stone_axe", "crimson_hyphae", "stripped_crimson_hyphae").await;
}

#[tokio::test]
async fn others_hear_an_axe_scrape_and_take_off_wax() {
    turns("iron_axe", "exposed_copper", "copper_block").await;
    turns("iron_axe", "waxed_copper_block", "copper_block").await;
}

#[tokio::test]
async fn a_hoe_tills_dirt_and_a_shovel_makes_a_path() {
    turns("iron_hoe", "grass_block", "farmland").await;
    turns("iron_hoe", "coarse_dirt", "dirt").await;
    turns("iron_shovel", "podzol", "dirt_path").await;
}

#[tokio::test]
async fn a_hoe_and_a_shovel_need_air_above_and_not_a_click_from_below() {
    let (instance, mut ann) = creative().await;
    for (tool, face) in [
        ("iron_hoe", BlockFace::Down),
        ("iron_shovel", BlockFace::Down),
    ] {
        set(&instance, &mut ann, "dirt").await;
        ann.set_creative_slot(HOTBAR, item(tool)).await.unwrap();
        use_and_wait(&mut ann, face).await;
        assert_blocks(&ann, &[(AT, state_of("dirt"))]);
    }
    instance.command("setblock 2 64 0 stone");
    for tool in ["iron_hoe", "iron_shovel"] {
        use_on(&mut ann, tool).await;
        assert_blocks(&ann, &[(AT, state_of("dirt"))]);
    }
    instance.shutdown().await;
}

#[tokio::test]
async fn a_hoe_takes_the_roots_out_of_rooted_dirt() {
    let (instance, mut ann) = creative().await;
    set(&instance, &mut ann, "rooted_dirt").await;
    let got = use_on(&mut ann, "iron_hoe").await;
    assert_blocks(&ann, &[(AT, state_of("dirt"))]);
    let roots = item("hanging_roots");
    let dropped =
        |s: &Seen| matches!(s, Seen::Dropped(Dropped::Item(_, stack)) if stack.item == roots);
    assert!(got.iter().any(dropped), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_tool_wears_in_survival() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    instance.command("give Ann iron_hoe");
    set(&instance, &mut ann.client, "dirt").await;
    ann.client.select_slot(0).await.unwrap();
    ann.use_on(AT).await;
    assert_blocks(&ann.client, &[(AT, state_of("farmland"))]);
    ann.wait(500).await;
    let hoe = ann.own.slots.iter().find(|s| s.1.item == item("iron_hoe"));
    assert_eq!(hoe.map(|s| s.1.damage), Some(1), "{:?}", ann.own);
    instance.shutdown().await;
}
