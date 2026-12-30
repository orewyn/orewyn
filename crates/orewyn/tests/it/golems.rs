//! Golems and the wither, built by a player or a dispenser: what a client sees.

use crate::common::clock::InGame;
use std::time::Duration;

use crate::common;

use common::building::{assert_blocks, joined, passes, place, start, state_of, world};
use common::logs;
use common::movement::PATIENCE;
use common::worlds::{entity_kind, no_others_for};
use orewyn::clock::{Clock as _, SystemClock};
use orewyn::instance::Instance;
use orewyn::tools::testclient::{Other, TestClient};

/// Where the body of what is built stands, beside the player.
const BASE: [i32; 3] = [2, 63, 0];

pub(crate) async fn creative() -> (Instance, TestClient) {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let ann = joined(&instance, "Ann").await;
    (instance, ann)
}

pub(crate) fn set(instance: &Instance, [x, y, z]: [i32; 3], block: &str) {
    instance.command(&format!("setblock {x} {y} {z} {block}"));
}

/// The kinds of the entities among `got`.
fn kinds(got: &[Other]) -> Vec<i32> {
    got.iter()
        .filter_map(|o| match o {
            Other::Spawned { kind, .. } => Some(*kind),
            _ => None,
        })
        .collect()
}

/// Whether Ann sees each of these blocks so.
fn shows(ann: &TestClient, want: &[([i32; 3], Option<u32>)]) -> bool {
    want.iter()
        .all(|&([x, y, z], state)| ann.block_at(x, y, z) == state)
}

/// Reads what Ann sees of others until `done` holds for it and for her blocks.
async fn settle(ann: &mut TestClient, done: impl Fn(&TestClient, &[Other]) -> bool) -> Vec<Other> {
    let deadline = SystemClock.now() + PATIENCE;
    let mut got = Vec::new();
    while !done(ann, &got) {
        assert!(SystemClock.now() < deadline, "{got:?} {:#?}", logs::lines());
        got.extend(ann.others_in(Duration::from_millis(100)).await.unwrap());
    }
    got
}

/// Checks that the entities of `got` are those of `want`, and that no other comes in the next
/// second and a half.
async fn only(ann: &mut TestClient, got: &[Other], want: &[i32]) {
    assert_eq!(kinds(got), want);
    no_others_for(ann, 1_500, |o| matches!(o, Other::Spawned { .. })).await;
}

/// Waits for the one entity of `kind` and for the blocks that building it leaves.
async fn built(ann: &mut TestClient, kind: &str, blocks: &[([i32; 3], Option<u32>)]) {
    let got = settle(ann, |ann, got| !kinds(got).is_empty() && shows(ann, blocks)).await;
    only(ann, &got, &[entity_kind(kind)]).await;
    assert_blocks(ann, blocks);
}

/// The kinds of the entities that appear in the next second and a half.
pub(crate) async fn appeared(ann: &mut TestClient) -> Vec<i32> {
    let got = ann.others_in(Duration::from_millis(1_500)).await.unwrap();
    got.iter()
        .filter_map(|o| match o {
            Other::Spawned { kind, .. } => Some(*kind),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn a_pumpkin_on_two_blocks_of_snow_makes_a_snow_golem() {
    let (instance, mut ann) = creative().await;
    set(&instance, BASE, "snow_block");
    set(&instance, [2, 64, 0], "snow_block");
    passes(&mut ann, [2, 64, 0], "snow_block").await;
    place(&mut ann, "carved_pumpkin", [2, 64, 0], 1).await;
    let air = state_of("air");
    let left = [(BASE, air), ([2, 64, 0], air), ([2, 65, 0], air)];
    built(&mut ann, "snow_golem", &left).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_pumpkin_on_a_t_of_iron_makes_an_iron_golem() {
    let (instance, mut ann) = creative().await;
    set(&instance, BASE, "iron_block");
    for z in -1..=1 {
        set(&instance, [2, 64, z], "iron_block");
    }
    passes(&mut ann, [2, 64, 1], "iron_block").await;
    place(&mut ann, "jack_o_lantern", [2, 64, 0], 1).await;
    let air = state_of("air");
    let left = [(BASE, air), ([2, 64, -1], air), ([2, 65, 0], air)];
    built(&mut ann, "iron_golem", &left).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_pumpkin_on_copper_makes_a_copper_golem_and_leaves_a_chest() {
    let (instance, mut ann) = creative().await;
    // A random tick would weather the chest before the assert.
    instance.command("gamerule random_tick_speed 0");
    set(&instance, BASE, "exposed_copper");
    passes(&mut ann, BASE, "exposed_copper").await;
    place(&mut ann, "carved_pumpkin", BASE, 1).await;
    let chest = state_of("exposed_copper_chest[facing=north]");
    let left = [(BASE, chest), ([2, 64, 0], state_of("air"))];
    built(&mut ann, "copper_golem", &left).await;
    instance.shutdown().await;
}

/// The T of a wither's body with the two outer skulls.
fn wither_but_one(instance: &Instance) {
    set(instance, BASE, "soul_sand");
    for z in -1..=1 {
        set(instance, [2, 64, z], "soul_soil");
    }
    for z in [-1, 1] {
        set(instance, [2, 65, z], "wither_skeleton_skull");
    }
}

#[tokio::test]
async fn the_third_skull_makes_the_wither() {
    let (instance, mut ann) = creative().await;
    wither_but_one(&instance);
    passes(&mut ann, [2, 65, 1], "wither_skeleton_skull").await;
    place(&mut ann, "wither_skeleton_skull", [2, 64, 0], 1).await;
    let air = state_of("air");
    let left = [(BASE, air), ([2, 65, -1], air), ([2, 65, 0], air)];
    built(&mut ann, "wither", &left).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_peaceful_world_builds_no_wither() {
    let (instance, mut ann) = creative().await;
    instance.command("difficulty peaceful");
    wither_but_one(&instance);
    passes(&mut ann, [2, 65, 1], "wither_skeleton_skull").await;
    place(&mut ann, "wither_skeleton_skull", [2, 64, 0], 1).await;
    // The skull is there, so the wither would be too.
    let air = state_of("air");
    let got = settle(&mut ann, |ann, _| ann.block_at(2, 65, 0) != air).await;
    only(&mut ann, &got, &[]).await;
    assert_blocks(&ann, &[(BASE, state_of("soul_sand"))]);
    instance.shutdown().await;
}

/// A dispenser at (3, 65, 0) that faces the head's place at (2, 65, 0), with one `item`,
/// gets power.
async fn dispense(instance: &Instance, ann: &mut TestClient, item: &str) {
    set(
        instance,
        [3, 65, 0],
        &format!("dispenser[facing=west]{{Items:[{{Slot:0b,id:\"minecraft:{item}\",count:1}}]}}"),
    );
    passes(ann, [3, 65, 0], "dispenser[facing=west]").await;
    set(instance, [4, 65, 0], "redstone_block");
}

#[tokio::test]
async fn a_dispensers_pumpkin_makes_a_golem() {
    let (instance, mut ann) = creative().await;
    set(&instance, BASE, "snow_block");
    set(&instance, [2, 64, 0], "snow_block");
    dispense(&instance, &mut ann, "carved_pumpkin").await;
    built(&mut ann, "snow_golem", &[(BASE, state_of("air"))]).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_dispenser_keeps_a_pumpkin_that_builds_nothing() {
    let (instance, mut ann) = creative().await;
    dispense(&instance, &mut ann, "carved_pumpkin").await;
    let powered = state_of("redstone_block");
    let got = settle(&mut ann, |ann, _| ann.block_at(4, 65, 0) == powered).await;
    only(&mut ann, &got, &[]).await;
    assert_blocks(&ann, &[([2, 65, 0], state_of("air"))]);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_dispenser_sets_a_skull_on_a_body_and_the_last_one_makes_the_wither() {
    let (instance, mut ann) = creative().await;
    set(&instance, BASE, "soul_sand");
    for z in -1..=1 {
        set(&instance, [2, 64, z], "soul_sand");
    }
    dispense(&instance, &mut ann, "wither_skeleton_skull").await;
    let skull = state_of("wither_skeleton_skull[rotation=4]");
    let got = settle(&mut ann, |ann, _| ann.block_at(2, 65, 0) == skull).await;
    only(&mut ann, &got, &[]).await;
    assert_blocks(&ann, &[([2, 65, 0], skull)]);

    set(&instance, [2, 65, 0], "air");
    set(&instance, [4, 65, 0], "air");
    wither_but_one(&instance);
    dispense(&instance, &mut ann, "wither_skeleton_skull").await;
    built(&mut ann, "wither", &[]).await;
    instance.shutdown().await;
}
