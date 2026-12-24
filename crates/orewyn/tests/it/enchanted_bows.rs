//! What the enchantments on a bow and a crossbow do (issue #666).

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::protocol::generated::types::{BlockFace, InteractionHand, PlayerActionKind};
use orewyn::tools::testclient::{Fought, Other, TestClient};

use crate::bows::shoot;
use crate::common;
use crate::enchanted_tools::{ann, equip};
use common::building::{joined, start, world};
use common::inventory::Player;

/// Numbers in the enchantment registry.
const FLAME: i32 = 12;
const INFINITY: i32 = 16;
const MULTISHOT: i32 = 24;
const PIERCING: i32 = 25;
const POWER: i32 = 26;
const PUNCH: i32 = 29;
const QUICK_CHARGE: i32 = 30;

/// Towards positive x, where Bob stands.
const EAST: (f32, f32) = (-90.0, -2.0);
/// The first hotbar slot in the player's window.
const HAND: i16 = 36;

/// Ann with an enchanted `weapon` and one arrow, and Bob six blocks to the east.
async fn pair(weapon: &str, enchantment: (i32, i32)) -> (Instance, Player, TestClient) {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = ann(&instance).await;
    let mut bob = joined(&instance, "Bob").await;
    ann.client.move_to(0.5, 63.0, 0.5).await.unwrap();
    bob.move_to(6.5, 63.0, 0.5).await.unwrap();
    equip(&instance, &mut ann, HAND, weapon, enchantment, 0).await;
    instance.command("give Ann arrow 1");
    ann.wait(600).await;
    bob.others_for(Duration::from_millis(300)).await.unwrap();
    (instance, ann, bob)
}

fn health(got: &[Fought]) -> Vec<f32> {
    let health = |f: &Fought| match f {
        Fought::Health(h) => Some(*h),
        _ => None,
    };
    got.iter().filter_map(health).collect()
}

/// Loads the crossbow by holding it for `ms`, then shoots it.
async fn crossbow(ann: &mut Player, ms: u64) {
    ann.client
        .use_item(InteractionHand::MainHand, EAST, 1)
        .await
        .unwrap();
    ann.wait(ms).await;
    ann.client
        .dig(
            PlayerActionKind::ReleaseUseItem,
            [0, 0, 0],
            BlockFace::Down,
            0,
        )
        .await
        .unwrap();
    ann.wait(500).await;
    ann.client
        .use_item(InteractionHand::MainHand, EAST, 2)
        .await
        .unwrap();
}

#[tokio::test]
async fn power_adds_to_the_damage_and_punch_to_the_push() {
    let (instance, mut ann, mut bob) = pair("bow", (POWER, 5)).await;
    shoot(&mut ann.client, EAST, 1300).await;
    let got = bob.fought_for(Duration::from_millis(800)).await.unwrap();
    // A full draw without it leaves at least 9 health; with level 5 at most 5.
    assert!(health(&got).first().is_some_and(|h| *h <= 5.0), "{got:?}");
    instance.shutdown().await;

    let (instance, mut ann, mut bob) = pair("bow", (PUNCH, 2)).await;
    shoot(&mut ann.client, EAST, 1300).await;
    let got = bob.fought_for(Duration::from_millis(800)).await.unwrap();
    let pushed = got
        .iter()
        .any(|f| matches!(f, Fought::Velocity { velocity, .. } if velocity.0 > 1.0));
    assert!(pushed, "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_flame_arrow_sets_alight_and_infinity_keeps_the_arrow() {
    let (instance, mut ann, mut bob) = pair("bow", (FLAME, 1)).await;
    shoot(&mut ann.client, EAST, 1300).await;
    let got = bob.fought_for(Duration::from_millis(2500)).await.unwrap();
    // The hit and then the burning.
    assert!(health(&got).len() >= 2, "{got:?}");
    instance.shutdown().await;

    let (instance, mut ann, _bob) = pair("bow", (INFINITY, 1)).await;
    shoot(&mut ann.client, EAST, 1300).await;
    ann.wait(800).await;
    assert_eq!(ann.own.at(37).map(|s| s.count), Some(1), "{:?}", ann.own);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_flame_arrow_melts_powder_snow() {
    let (instance, mut ann, _bob) = pair("bow", (FLAME, 1)).await;
    instance.command("fill 2 63 0 4 65 0 powder_snow");
    ann.wait(600).await;
    shoot(&mut ann.client, EAST, 1300).await;
    ann.wait(800).await;
    let air = |x, y| ann.client.block_at(x, y, 0) == ann.client.block_at(x, 70, 0);
    let melted = (2..=4).any(|x| (63..=65).any(|y| air(x, y)));
    assert!(melted, "no powder snow melted");
    instance.shutdown().await;
}

#[tokio::test]
async fn multishot_loads_and_shoots_three_arrows() {
    let (instance, mut ann, mut bob) = pair("crossbow", (MULTISHOT, 1)).await;
    crossbow(&mut ann, 1600).await;
    let got = bob.others_for(Duration::from_millis(600)).await.unwrap();
    let arrows = got.iter().filter(|o| matches!(o, Other::Spawned { .. }));
    assert_eq!(arrows.count(), 3, "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn quick_charge_loads_sooner() {
    let (instance, mut ann, mut bob) = pair("crossbow", (QUICK_CHARGE, 3)).await;
    // Level 3 loads in 10 ticks; without it a crossbow needs 25.
    crossbow(&mut ann, 800).await;
    let got = bob.fought_for(Duration::from_millis(800)).await.unwrap();
    assert!(!health(&got).is_empty(), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_piercing_arrow_hurts_two_players_in_a_row() {
    let (instance, mut ann, mut bob) = pair("crossbow", (PIERCING, 1)).await;
    let mut carl = joined(&instance, "Carl").await;
    carl.move_to(9.5, 63.0, 0.5).await.unwrap();
    crossbow(&mut ann, 1600).await;
    let (first, second) = tokio::join!(
        bob.fought_for(Duration::from_millis(1500)),
        carl.fought_for(Duration::from_millis(1500))
    );
    let (first, second) = (first.unwrap(), second.unwrap());
    assert!(!health(&first).is_empty(), "{first:?}");
    assert!(!health(&second).is_empty(), "{second:?}");
    instance.shutdown().await;
}
