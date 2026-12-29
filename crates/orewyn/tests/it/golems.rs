//! Golems and the wither, built by a player or a dispenser: what a client sees.

use crate::common::clock::InGame;
use std::time::Duration;

use crate::common;

use common::building::{assert_blocks, joined, place, start, state_of, world};
use common::worlds::entity_kind;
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
    appeared(&mut ann).await;
    place(&mut ann, "carved_pumpkin", [2, 64, 0], 1).await;
    assert_eq!(appeared(&mut ann).await, [entity_kind("snow_golem")]);
    let air = state_of("air");
    assert_blocks(&ann, &[(BASE, air), ([2, 64, 0], air), ([2, 65, 0], air)]);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_pumpkin_on_a_t_of_iron_makes_an_iron_golem() {
    let (instance, mut ann) = creative().await;
    set(&instance, BASE, "iron_block");
    for z in -1..=1 {
        set(&instance, [2, 64, z], "iron_block");
    }
    appeared(&mut ann).await;
    place(&mut ann, "jack_o_lantern", [2, 64, 0], 1).await;
    assert_eq!(appeared(&mut ann).await, [entity_kind("iron_golem")]);
    let air = state_of("air");
    assert_blocks(&ann, &[(BASE, air), ([2, 64, -1], air), ([2, 65, 0], air)]);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_pumpkin_on_copper_makes_a_copper_golem_and_leaves_a_chest() {
    let (instance, mut ann) = creative().await;
    // A random tick would weather the chest before the assert.
    instance.command("gamerule random_tick_speed 0");
    set(&instance, BASE, "exposed_copper");
    appeared(&mut ann).await;
    place(&mut ann, "carved_pumpkin", BASE, 1).await;
    assert_eq!(appeared(&mut ann).await, [entity_kind("copper_golem")]);
    let chest = state_of("exposed_copper_chest[facing=north]");
    assert_blocks(&ann, &[(BASE, chest), ([2, 64, 0], state_of("air"))]);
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
    appeared(&mut ann).await;
    place(&mut ann, "wither_skeleton_skull", [2, 64, 0], 1).await;
    assert_eq!(appeared(&mut ann).await, [entity_kind("wither")]);
    let air = state_of("air");
    assert_blocks(&ann, &[(BASE, air), ([2, 65, -1], air), ([2, 65, 0], air)]);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_peaceful_world_builds_no_wither() {
    let (instance, mut ann) = creative().await;
    instance.command("difficulty peaceful");
    wither_but_one(&instance);
    appeared(&mut ann).await;
    place(&mut ann, "wither_skeleton_skull", [2, 64, 0], 1).await;
    assert_eq!(appeared(&mut ann).await, Vec::<i32>::new());
    assert_blocks(&ann, &[(BASE, state_of("soul_sand"))]);
    instance.shutdown().await;
}

/// A dispenser at (3, 65, 0) that faces the head's place at (2, 65, 0), with one `item`.
async fn dispensed(instance: &Instance, ann: &mut TestClient, item: &str) -> Vec<i32> {
    set(
        instance,
        [3, 65, 0],
        &format!("dispenser[facing=west]{{Items:[{{Slot:0b,id:\"minecraft:{item}\",count:1}}]}}"),
    );
    appeared(ann).await;
    set(instance, [4, 65, 0], "redstone_block");
    appeared(ann).await
}

#[tokio::test]
async fn a_dispensers_pumpkin_makes_a_golem() {
    let (instance, mut ann) = creative().await;
    set(&instance, BASE, "snow_block");
    set(&instance, [2, 64, 0], "snow_block");
    let got = dispensed(&instance, &mut ann, "carved_pumpkin").await;
    assert_eq!(got, [entity_kind("snow_golem")]);
    assert_blocks(&ann, &[(BASE, state_of("air"))]);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_dispenser_keeps_a_pumpkin_that_builds_nothing() {
    let (instance, mut ann) = creative().await;
    let got = dispensed(&instance, &mut ann, "carved_pumpkin").await;
    assert_eq!(got, Vec::<i32>::new());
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
    let got = dispensed(&instance, &mut ann, "wither_skeleton_skull").await;
    assert_eq!(got, Vec::<i32>::new());
    let skull = state_of("wither_skeleton_skull[rotation=4]");
    assert_blocks(&ann, &[([2, 65, 0], skull)]);

    set(&instance, [2, 65, 0], "air");
    set(&instance, [4, 65, 0], "air");
    wither_but_one(&instance);
    let got = dispensed(&instance, &mut ann, "wither_skeleton_skull").await;
    assert_eq!(got, [entity_kind("wither")]);
    instance.shutdown().await;
}
