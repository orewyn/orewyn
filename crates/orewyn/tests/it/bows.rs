//! Players shoot arrows from bows and throw tridents, hit each other and pick them up again
//! (issues #643, #644 and #675 for crossbows). The submodule holds the other items that
//! are used over time.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::protocol::generated::types::{BlockFace, InteractionHand, PlayerActionKind};
use orewyn::tools::testclient::{Dropped, Fought, Other, Seen, TestClient};

use crate::common;
use common::building::{joined, start, world};
use common::worlds::seen;

mod held_uses;

/// Towards positive x, where Bob stands.
const EAST: f32 = -90.0;

/// Ann with a bow in her hand and `arrows`, and Bob six blocks to the east.
async fn pair(arrows: u8) -> (Instance, TestClient, TestClient) {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    bob.move_to(6.5, 63.0, 0.5).await.unwrap();
    instance.command("give Ann bow 1");
    if arrows > 0 {
        instance.command(&format!("give Ann arrow {arrows}"));
    }
    ann.others_for(Duration::from_millis(600)).await.unwrap();
    bob.others_for(Duration::from_millis(300)).await.unwrap();
    (instance, ann, bob)
}

/// Draws the bow for `ms` milliseconds and lets go.
pub(crate) async fn shoot(client: &mut TestClient, look: (f32, f32), ms: u64) {
    client
        .use_item(InteractionHand::MainHand, look, 1)
        .await
        .unwrap();
    client.seen_for(Duration::from_millis(ms)).await.unwrap();
    client
        .dig(
            PlayerActionKind::ReleaseUseItem,
            [0, 0, 0],
            BlockFace::Down,
            0,
        )
        .await
        .unwrap();
}

/// How many things that are no player came into view.
fn spawned(got: &[Other]) -> usize {
    let thing = |o: &&Other| matches!(o, Other::Spawned { .. });
    got.iter().filter(thing).count()
}

#[tokio::test]
async fn a_full_draw_hurts_the_player_it_hits() {
    let (instance, mut ann, mut bob) = pair(1).await;
    // A little up, as the arrow falls on the way.
    shoot(&mut ann, (EAST, -2.0), 1300).await;
    let got = bob.fought_for(Duration::from_millis(800)).await.unwrap();
    let health = got.iter().find_map(|f| match f {
        Fought::Health(h) => Some(*h),
        _ => None,
    });
    // Speed 3 does 6, and a full draw up to 5 more.
    assert!(health.is_some_and(|h| (9.0..=14.0).contains(&h)), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn an_arrow_in_the_ground_is_picked_up_again() {
    let (instance, mut ann, _bob) = pair(1).await;
    // At the feet of the shooter.
    shoot(&mut ann, (180.0, 80.0), 600).await;
    let got = seen(&mut ann, 1500).await;
    let taken = |s: &Seen| matches!(s, Seen::Dropped(Dropped::Taken(_, _, 1)));
    assert!(got.iter().any(taken), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_bow_without_arrows_shoots_nothing() {
    let (instance, mut ann, mut bob) = pair(0).await;
    shoot(&mut ann, (180.0, -10.0), 1100).await;
    let got = bob.others_for(Duration::from_millis(500)).await.unwrap();
    assert_eq!(spawned(&got), 0, "{got:?}");
    instance.shutdown().await;
}

/// Ann with a trident in her hand, and Bob four blocks to the east.
async fn trident() -> (Instance, TestClient, TestClient) {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    bob.move_to(4.5, 63.0, 0.5).await.unwrap();
    instance.command("give Ann trident 1");
    ann.others_for(Duration::from_millis(600)).await.unwrap();
    bob.others_for(Duration::from_millis(300)).await.unwrap();
    (instance, ann, bob)
}

#[tokio::test]
async fn a_thrown_trident_does_eight_damage() {
    let (instance, mut ann, mut bob) = trident().await;
    shoot(&mut ann, (EAST, 0.0), 700).await;
    let got = bob.fought_for(Duration::from_millis(800)).await.unwrap();
    assert!(got.contains(&Fought::Health(12.0)), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_thrown_trident_is_picked_up_with_its_wear() {
    let (instance, mut ann, _bob) = trident().await;
    shoot(&mut ann, (180.0, 80.0), 700).await;
    let got = seen(&mut ann, 1500).await;
    let taken = |s: &Seen| matches!(s, Seen::Dropped(Dropped::Taken(_, _, 1)));
    assert!(got.iter().any(taken), "{got:?}");
    let back = got.iter().rev().find_map(|s| match s {
        Seen::Screen(screen) => screen.slots.first().map(|(_, stack)| stack.damage),
        _ => None,
    });
    assert_eq!(back, Some(1), "{got:?}");
    instance.shutdown().await;
}

/// How many components beside the damage the first hotbar slot changed to last.
fn charged(got: &[Seen]) -> Option<usize> {
    got.iter().rev().find_map(|s| match s {
        Seen::Screen(screen) => Some(screen.components.len()),
        _ => None,
    })
}

#[tokio::test]
async fn a_loaded_crossbow_keeps_its_arrow_and_shoots_it_later() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    bob.move_to(6.5, 63.0, 0.5).await.unwrap();
    instance.command("give Ann crossbow 1");
    instance.command("give Ann arrow 1");
    ann.others_for(Duration::from_millis(600)).await.unwrap();
    bob.others_for(Duration::from_millis(300)).await.unwrap();

    ann.use_item(InteractionHand::MainHand, (EAST, 0.0), 1)
        .await
        .unwrap();
    ann.seen_for(Duration::from_millis(1600)).await.unwrap();
    ann.dig(
        PlayerActionKind::ReleaseUseItem,
        [0, 0, 0],
        BlockFace::Down,
        0,
    )
    .await
    .unwrap();
    let loaded = seen(&mut ann, 600).await;
    assert_eq!(charged(&loaded), Some(1), "{loaded:?}");

    ann.use_item(InteractionHand::MainHand, (EAST, 0.0), 2)
        .await
        .unwrap();
    let got = bob.fought_for(Duration::from_millis(800)).await.unwrap();
    let health = got.iter().find_map(|f| match f {
        Fought::Health(h) => Some(*h),
        _ => None,
    });
    // Speed 3.15 does 7, and a crossbow's arrow up to 5 more.
    assert!(health.is_some_and(|h| (8.0..=13.0).contains(&h)), "{got:?}");
    let empty = seen(&mut ann, 300).await;
    assert_eq!(charged(&empty), Some(0), "{empty:?}");
    instance.shutdown().await;
}

/// Shoots Bob with what Ann holds while `pvp` is off: it flies on past them, as in
/// vanilla, and they lose no health.
async fn flies_past(instance: Instance, mut ann: TestClient, mut bob: TestClient, ms: u64) {
    instance.command("gamerule pvp false");
    // A wall behind Bob, so that what passes them stops where Ann still sees it.
    instance.command("fill 10 63 -2 10 68 3 stone");
    ann.others_for(Duration::from_millis(300)).await.unwrap();
    shoot(&mut ann, (EAST, -2.0), ms).await;
    let flown = ann.others_for(Duration::from_millis(1500)).await.unwrap();
    let farthest = flown.iter().filter_map(|o| match o {
        Other::Moved { position, .. } => Some(position.0),
        _ => None,
    });
    let farthest = farthest.fold(0.0, f64::max);
    assert!(farthest > 8.0, "{farthest}: {flown:?}");
    let got = bob.fought_for(Duration::from_millis(300)).await.unwrap();
    let hurt = got.iter().any(|f| matches!(f, Fought::Health(_)));
    assert!(!hurt, "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn pvp_off_lets_an_arrow_fly_past_a_player() {
    let (instance, ann, bob) = pair(1).await;
    flies_past(instance, ann, bob, 1300).await;
}

#[tokio::test]
async fn pvp_off_lets_a_trident_fly_past_a_player() {
    let (instance, ann, bob) = trident().await;
    flies_past(instance, ann, bob, 700).await;
}
