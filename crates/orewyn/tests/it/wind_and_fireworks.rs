//! Players throw wind charges, and light fireworks on the ground, from an elytra and out of a
//! crossbow (issue #646).

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::protocol::generated::types::{BlockFace, ContainerInput, InteractionHand};
use orewyn::tools::testclient::{Fought, Other, TestClient};
use serde_json::Value;

use crate::common;
use common::building::{assert_blocks, joined, start, state_of, world};
use common::inventory::wear_elytra;
use common::worlds::seen;

/// Towards positive x, where Bob stands.
const EAST: f32 = -90.0;
/// Ann with `held` in her hand, and Bob `east` blocks from her, both on the ground.
async fn pair(held: &str, east: f64) -> (Instance, TestClient, TestClient) {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    bob.move_to(0.5 + east, 63.0, 0.5).await.unwrap();
    if !held.is_empty() {
        instance.command(&format!("give Ann {held}"));
    }
    ann.others_for(Duration::from_millis(600)).await.unwrap();
    bob.others_for(Duration::from_millis(300)).await.unwrap();
    (instance, ann, bob)
}

/// Crafts three rockets with one star and puts them in `slot` of the inventory window:
/// gunpowder and dye make the star, then paper, gunpowder and the star make the rockets.
async fn craft_starred(instance: &Instance, ann: &mut TestClient, slot: i16, from: i16) {
    for item in ["gunpowder 2", "red_dye 1", "paper 1"] {
        instance.command(&format!("give Ann {item}"));
    }
    seen(ann, 600).await;
    let [powder, dye, paper] = [from, from + 1, from + 2];
    for (at, button) in [
        (powder, 0),
        (1, 1),
        (powder, 0),
        (dye, 0),
        (2, 0),
        // The star leaves the grid, then goes back in beside what is added.
        (0, 0),
        (3, 0),
        (powder, 0),
        (1, 0),
        (paper, 0),
        (2, 0),
        (0, 0),
        (slot, 0),
    ] {
        ann.click(0, at, button, ContainerInput::Pickup)
            .await
            .unwrap();
        seen(ann, 100).await;
    }
    seen(ann, 300).await;
}

async fn throw(client: &mut TestClient, look: (f32, f32), sequence: i32) {
    client
        .use_item(InteractionHand::MainHand, look, sequence)
        .await
        .unwrap();
}

/// What vanilla's mannequin lost and was pushed by in the case `name`.
fn vanilla(name: &str) -> (f64, [f64; 3]) {
    let path = format!(
        "{}/tests/vanilla/projectiles/recordings/{name}.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(path).unwrap();
    let victim: Value = serde_json::from_str::<Value>(&text).unwrap()["victims"][0].clone();
    let push = [0, 1, 2].map(|a| victim["push"][a].as_f64().unwrap());
    (victim["lost"].as_f64().unwrap(), push)
}

/// The entity IDs of what is no player and came into view.
fn spawned(got: &[Other]) -> Vec<i32> {
    got.iter()
        .filter_map(|o| match o {
            Other::Spawned { id, .. } => Some(*id),
            _ => None,
        })
        .collect()
}

fn health(got: &[Fought]) -> Option<f32> {
    got.iter().find_map(|f| match f {
        Fought::Health(h) => Some(*h),
        _ => None,
    })
}

#[tokio::test]
async fn a_wind_charge_opens_what_a_hand_could() {
    let (instance, mut ann, _bob) = pair("wind_charge 16", 8.0).await;
    for (at, block) in [
        ([-1, 63, 0], "oak_door[half=lower]"),
        ([-1, 64, 0], "oak_door[half=upper]"),
        ([1, 63, 0], "iron_trapdoor"),
        ([0, 63, 1], "lever[face=floor]"),
        ([0, 63, -1], "candle[lit=true]"),
    ] {
        let [x, y, z] = at;
        instance.command(&format!("setblock {x} {y} {z} {block}"));
    }
    seen(&mut ann, 600).await;
    throw(&mut ann, (0.0, 90.0), 1).await;
    seen(&mut ann, 800).await;
    assert_blocks(
        &ann,
        &[
            ([-1, 63, 0], state_of("oak_door[half=lower,open=true]")),
            ([-1, 64, 0], state_of("oak_door[half=upper,open=true]")),
            ([1, 63, 0], state_of("iron_trapdoor")),
            ([0, 63, 1], state_of("lever[face=floor,powered=true]")),
            ([0, 63, -1], state_of("candle[lit=false]")),
        ],
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn a_wind_burst_pushes_a_player_as_vanilla_does_and_does_not_hurt_them() {
    // The case `gusts`: the victim is one block east of where the charge is thrown down.
    let (lost, push) = vanilla("gusts");
    let (instance, mut ann, mut bob) = pair("wind_charge 16", 1.0).await;
    throw(&mut ann, (0.0, 90.0), 1).await;
    let got = bob.fought_for(Duration::from_millis(800)).await.unwrap();
    let pushed = got.iter().find_map(|f| match f {
        Fought::Impulse { velocity, .. } => Some(*velocity),
        _ => None,
    });
    let (x, y, z) = pushed.unwrap_or_else(|| panic!("no push: {got:?}"));
    // The throw scatters a little, as vanilla's does.
    let off = [x - push[0], y - push[1], z - push[2]];
    assert!(off.iter().all(|v| v.abs() < 0.04), "{pushed:?} {push:?}");
    assert!(lost == 0.0 && health(&got).is_none(), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_rocket_with_stars_hurts_as_vanillas_does() {
    // The case `burst`: lit on the floor under a block, the victim two blocks east.
    let (lost, _) = vanilla("burst");
    let (instance, mut ann, mut bob) = pair("", 2.0).await;
    craft_starred(&instance, &mut ann, 36, 36).await;
    ann.move_to(-2.5, 63.0, 0.5).await.unwrap();
    instance.command("setblock 0 66 0 stone");
    seen(&mut ann, 300).await;
    ann.use_item_on([0, 62, 0], BlockFace::Up, 1).await.unwrap();
    let got = bob.fought_for(Duration::from_millis(1500)).await.unwrap();
    let left = health(&got).unwrap_or_else(|| panic!("not hurt: {got:?}"));
    assert!((f64::from(20.0 - left) - lost).abs() < 0.1, "{left} {lost}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_rocket_without_stars_rises_and_is_gone() {
    let (instance, mut ann, mut bob) = pair("firework_rocket 4", 3.0).await;
    ann.use_item_on([0, 62, 0], BlockFace::Up, 1).await.unwrap();
    let got = bob.others_for(Duration::from_millis(2500)).await.unwrap();
    let ids = spawned(&got);
    assert_eq!(ids.len(), 1, "{got:?}");
    let rose = got.iter().any(
        |o| matches!(o, Other::Moved { id, position, .. } if *id == ids[0] && position.1 > 70.0),
    );
    let gone = got
        .iter()
        .any(|o| matches!(o, Other::Removed(gone) if gone.contains(&ids[0])));
    assert!(rose && gone, "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_glider_takes_the_rocket_along() {
    let (instance, mut ann, mut bob) = pair("", 3.0).await;
    wear_elytra(&instance, &mut ann, "Ann").await;
    instance.command("give Ann firework_rocket 4");
    seen(&mut ann, 300).await;
    ann.move_to(0.5, 70.0, 0.5).await.unwrap();
    // In the air, a use lights nothing until she glides.
    throw(&mut ann, (180.0, 0.0), 1).await;
    let got = bob.others_for(Duration::from_millis(300)).await.unwrap();
    assert!(spawned(&got).is_empty(), "{got:?}");
    ann.glide().await.unwrap();
    seen(&mut ann, 200).await;
    throw(&mut ann, (180.0, 0.0), 2).await;
    let got = bob.others_for(Duration::from_millis(300)).await.unwrap();
    let ids = spawned(&got);
    assert_eq!(ids.len(), 1, "{got:?}");
    ann.move_to(0.5, 70.0, -6.5).await.unwrap();
    let got = bob.others_for(Duration::from_millis(400)).await.unwrap();
    let follows = got.iter().any(
        |o| matches!(o, Other::Moved { id, position, .. } if *id == ids[0] && position.2 < -5.0),
    );
    assert!(follows, "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_crossbow_shoots_the_rocket_of_the_off_hand() {
    let (instance, mut ann, mut bob) = pair("crossbow 1", 6.0).await;
    // Slot 45 is the off hand.
    craft_starred(&instance, &mut ann, 45, 37).await;
    throw(&mut ann, (EAST, 0.0), 1).await;
    seen(&mut ann, 1600).await;
    ann.release_use_item(3).await.unwrap();
    seen(&mut ann, 300).await;
    throw(&mut ann, (EAST, 0.0), 2).await;
    let got = bob.fought_for(Duration::from_millis(800)).await.unwrap();
    assert!(health(&got).is_some_and(|h| h < 20.0), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_click_outside_the_block_lights_no_rocket() {
    let (instance, mut ann, mut bob) = pair("firework_rocket 4", 3.0).await;
    ann.use_item_on_at([0, 62, 0], BlockFace::Up, 1000.0, 1)
        .await
        .unwrap();
    let got = bob.others_for(Duration::from_millis(400)).await.unwrap();
    assert!(spawned(&got).is_empty(), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_wind_charge_thrown_at_the_sky_does_not_fly_for_ever() {
    let (instance, mut ann, mut bob) = pair("wind_charge 16", 3.0).await;
    throw(&mut ann, (0.0, -90.0), 1).await;
    // It passes 30 blocks over the top of the world, at 1.5 blocks a tick.
    let got = bob.others_for(Duration::from_secs(13)).await.unwrap();
    let ids = spawned(&got);
    let gone = got
        .iter()
        .any(|o| matches!(o, Other::Removed(gone) if ids.iter().any(|id| gone.contains(id))));
    assert!(ids.len() == 1 && gone, "{ids:?}");
    instance.shutdown().await;
}
