//! A spear against mobs, and one that is held up while its holder moves (issue #3152).

use crate::common::scene;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::{
    BlockFace, InteractionHand, PlayerActionKind,
};
use orewyn::tools::testclient::{Fought, Other, TestClient};

use crate::common::building::{handled, joined};
use crate::common::clock::InGame;
use crate::common::fights::fought_for_ticks;
use crate::common::worlds::{fought_until, others_until};
use crate::melee::{Duel, duel, health, rest};
use crate::melee_enchanted::equip;
use crate::mobs_hurt::{config, next, spawned};

/// The first hotbar slot in the player's window, and a number in the enchantment registry.
const HELD: i16 = 36;
const SHARPNESS: i32 = 34;
const OFF_HAND: i16 = 45;

/// Ann with a diamond spear in hand, looking towards positive x, ready to stab.
async fn armed() -> Duel {
    let mut d = duel("").await;
    d.bob.move_to(9.5, 64.0, 0.5).await.unwrap();
    handled(&mut d.bob).await;
    equip(&mut d, "Ann", HELD, "diamond_spear", SHARPNESS, 0).await;
    d.ann.look(-90.0, 0.0).await.unwrap();
    rest(&mut d, 70).await;
    d
}

/// Ann in survival with a diamond spear, looking towards positive x at a cow that stands
/// still at `x`, ready to stab. The cow as her client numbers it.
async fn ranch(x: f64) -> (Instance, TestClient, i32) {
    let instance = scene::start(&config(None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    scene::stack(&instance, "Ann", "diamond_spear");
    scene::summon(&instance, "cow", [x, 63.0, 0.5], "{NoAI:1b}");
    let got = next(&mut ann, |s| !spawned(s, "cow").is_empty()).await;
    let cow = spawned(&got, "cow")[0];
    // Down, as a cow is lower than her eyes.
    ann.look(-90.0, 12.0).await.unwrap();
    fought_for_ticks(&instance, &mut ann, 70).await;
    (instance, ann, cow)
}

async fn hurts(ann: &mut TestClient, cow: i32) {
    let damaged = Other::Damaged(cow);
    let seen = others_until(ann, |got| got.contains(&damaged)).await;
    assert!(seen.contains(&damaged), "{seen:?}");
}

/// Ann raises her spear, waits past its delay and walks forward, `step` blocks a tick,
/// to `end`. What Bob was told of his health.
async fn charge(d: &mut Duel, step: f64, end: f64) -> Vec<f32> {
    let hand = InteractionHand::MainHand;
    d.ann.use_item(hand, (-90.0, 0.0), 1).await.unwrap();
    rest(d, 15).await;
    let mut x = 0.5;
    let mut told = Vec::new();
    while x + step <= end {
        x += step;
        d.ann.move_to(x, 64.0, 0.5).await.unwrap();
        let (_, bob) = tokio::join!(
            fought_for_ticks(&d.instance, &mut d.ann, 1),
            fought_for_ticks(&d.instance, &mut d.bob, 1)
        );
        told.extend(health(&bob));
    }
    let (_, bob) = tokio::join!(
        fought_for_ticks(&d.instance, &mut d.ann, 5),
        fought_for_ticks(&d.instance, &mut d.bob, 5)
    );
    told.extend(health(&bob));
    told
}

#[tokio::test]
async fn a_spear_held_up_hurts_by_the_speed_of_its_holder() {
    // 6 and 10 blocks a second: the hand's 1 and 1.075 for each block a second.
    for (step, left) in [(0.3, 13.0), (0.5, 9.0)] {
        let mut d = armed().await;
        let told = charge(&mut d, step, 6.0).await;
        assert_eq!(told.first(), Some(&left), "{step} {told:?}");
        d.instance.shutdown().await;
    }
}

#[tokio::test]
async fn a_spear_held_up_by_one_who_stands_hurts_nobody() {
    let mut d = armed().await;
    d.bob.move_to(3.5, 64.0, 0.5).await.unwrap();
    handled(&mut d.bob).await;
    let told = charge(&mut d, 0.0001, 0.501).await;
    assert!(told.is_empty(), "{told:?}");
    d.instance.shutdown().await;
}

#[tokio::test]
async fn a_spear_held_up_hurts_a_mob() {
    let (instance, mut ann, cow) = ranch(9.5).await;
    let hand = InteractionHand::MainHand;
    ann.use_item(hand, (-90.0, 12.0), 1).await.unwrap();
    fought_for_ticks(&instance, &mut ann, 15).await;
    let mut seen = Vec::new();
    for step in 1..=15 {
        let x = 0.5 + f64::from(step) * 0.4;
        ann.move_to(x, 63.0, 0.5).await.unwrap();
        seen.extend(ann.others_in(Duration::from_millis(50)).await.unwrap());
    }
    if !seen.contains(&Other::Damaged(cow)) {
        hurts(&mut ann, cow).await;
    }
    instance.shutdown().await;
}

#[tokio::test]
async fn a_jab_hurts_a_mob() {
    let (instance, mut ann, cow) = ranch(4.0).await;
    ann.dig(PlayerActionKind::Stab, [0, 0, 0], BlockFace::Down, 0)
        .await
        .unwrap();
    hurts(&mut ann, cow).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_jab_knocks_back_through_a_raised_shield() {
    let mut d = armed().await;
    d.bob.move_to(3.5, 64.0, 0.5).await.unwrap();
    handled(&mut d.bob).await;
    equip(&mut d, "Bob", OFF_HAND, "shield", SHARPNESS, 0).await;
    d.bob.look(90.0, 0.0).await.unwrap();
    let hand = InteractionHand::OffHand;
    d.bob.use_item(hand, (90.0, 0.0), 1).await.unwrap();
    rest(&mut d, 20).await;
    d.ann
        .dig(PlayerActionKind::Stab, [0, 0, 0], BlockFace::Down, 0)
        .await
        .unwrap();
    let pushed = |f: &Fought| matches!(f, Fought::Velocity { velocity, .. } if velocity.0 > 0.3);
    let got = fought_until(&mut d.bob, |got| got.iter().any(pushed)).await;
    assert!(got.iter().any(pushed), "{got:?}");
    assert!(health(&got).iter().all(|h| *h >= 20.0), "{got:?}");
    d.instance.shutdown().await;
}
