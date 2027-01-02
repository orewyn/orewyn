//! Players shoot arrows from bows and throw tridents, hit each other and pick them up again
//! (issues #643, #644 and #675 for crossbows). The submodule holds the other items that
//! are used over time.

use crate::common::answers::seen_until;
use crate::common::clock::InGame;
use crate::common::fights::no_fight_for;
use crate::common::scene;
use crate::common::scene_fight;
use crate::common::worlds::{fought_until, no_others_for};
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::protocol::generated::types::{BlockFace, InteractionHand, PlayerActionKind};
use orewyn::tools::testclient::{Dropped, Fought, Other, Seen, TestClient};

use crate::common;
use common::building::{HOTBAR, handled, joined, until_holds, world};
use common::worlds::others_until;

pub(crate) mod held_uses;

/// Towards positive x, where Bob stands.
const EAST: f32 = -90.0;

/// Ann with what `gives` gives her, and Bob `east` blocks along the x axis.
async fn duel(east: f64, gives: &[&str]) -> (Instance, TestClient, TestClient) {
    let instance = scene::start(&world("survival", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    bob.move_to(east, 63.0, 0.5).await.unwrap();
    handled(&mut bob).await;
    for item in gives {
        scene::stack(&instance, "Ann", item);
    }
    // Each `give` fills the next slot of the hotbar.
    let last = gives
        .last()
        .and_then(|give| give.split(' ').next())
        .unwrap();
    let slot = HOTBAR + i16::try_from(gives.len() - 1).unwrap();
    until_holds(&mut ann, slot, last).await;
    (instance, ann, bob)
}

/// Ann with a bow and one arrow, and Bob six blocks to the east.
async fn archers() -> (Instance, TestClient, TestClient) {
    duel(6.5, &["bow 1", "arrow 1"]).await
}

/// Ann with a trident in her hand, and Bob four blocks to the east.
async fn trident() -> (Instance, TestClient, TestClient) {
    duel(4.5, &["trident 1"]).await
}

/// Draws the bow for `ms` milliseconds and lets go.
pub(crate) async fn shoot(client: &mut TestClient, look: (f32, f32), ms: u64) {
    client
        .use_item(InteractionHand::MainHand, look, 1)
        .await
        .unwrap();
    client.seen_in(Duration::from_millis(ms)).await.unwrap();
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

/// Something that is no player came into view.
fn thing(o: &Other) -> bool {
    matches!(o, Other::Spawned { .. })
}

/// The first health that the client was told of.
pub(crate) fn health(got: &[Fought]) -> Option<f32> {
    got.iter().find_map(|f| match f {
        Fought::Health(h) => Some(*h),
        _ => None,
    })
}

fn taken(s: &Seen) -> bool {
    matches!(s, Seen::Dropped(Dropped::Taken(_, _, 1)))
}

/// The damage of what the last screen that holds something shows first.
fn worn(got: &[Seen]) -> Option<i32> {
    got.iter().rev().find_map(|s| match s {
        Seen::Screen(screen) => screen.slots.first().map(|(_, stack)| stack.damage),
        _ => None,
    })
}

#[tokio::test]
async fn a_full_draw_hurts_the_player_it_hits() {
    let (instance, mut ann, mut bob) = archers().await;
    // A little up, as the arrow falls on the way.
    shoot(&mut ann, (EAST, -2.0), 1300).await;
    let got = fought_until(&mut bob, |got| health(got).is_some()).await;
    // Speed 3 does 6, and a full draw up to 5 more.
    let health = health(&got);
    assert!(health.is_some_and(|h| (9.0..=14.0).contains(&h)), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn an_arrow_in_the_ground_is_picked_up_again() {
    let (instance, mut ann, _bob) = archers().await;
    // At the feet of the shooter.
    shoot(&mut ann, (180.0, 80.0), 600).await;
    let got = seen_until(&mut ann, |got| got.iter().any(taken)).await;
    assert!(got.iter().any(taken), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_bow_without_arrows_shoots_nothing() {
    let (instance, mut ann, mut bob) = duel(6.5, &["bow 1"]).await;
    shoot(&mut ann, (180.0, -10.0), 1100).await;
    handled(&mut ann).await;
    no_others_for(&mut bob, 500, thing).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_thrown_trident_does_eight_damage() {
    let (instance, mut ann, mut bob) = trident().await;
    shoot(&mut ann, (EAST, 0.0), 700).await;
    let hit = Fought::Health(12.0);
    let got = fought_until(&mut bob, |got| got.contains(&hit)).await;
    assert!(got.contains(&hit), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_thrown_trident_is_picked_up_with_its_wear() {
    let (instance, mut ann, _bob) = trident().await;
    shoot(&mut ann, (180.0, 80.0), 700).await;
    let back = |got: &[Seen]| got.iter().any(taken) && worn(got).is_some();
    let got = seen_until(&mut ann, back).await;
    assert!(got.iter().any(taken), "{got:?}");
    assert_eq!(worn(&got), Some(1), "{got:?}");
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
    let (instance, mut ann, mut bob) = duel(6.5, &["crossbow 1", "arrow 1"]).await;
    ann.use_item(InteractionHand::MainHand, (EAST, 0.0), 1)
        .await
        .unwrap();
    ann.seen_in(Duration::from_millis(1600)).await.unwrap();
    ann.dig(
        PlayerActionKind::ReleaseUseItem,
        [0, 0, 0],
        BlockFace::Down,
        0,
    )
    .await
    .unwrap();
    let loaded = seen_until(&mut ann, |got| charged(got) == Some(1)).await;
    assert_eq!(charged(&loaded), Some(1), "{loaded:?}");

    ann.use_item(InteractionHand::MainHand, (EAST, 0.0), 2)
        .await
        .unwrap();
    let got = fought_until(&mut bob, |got| health(got).is_some()).await;
    // Speed 3.15 does 7, and a crossbow's arrow up to 5 more.
    let health = health(&got);
    assert!(health.is_some_and(|h| (8.0..=13.0).contains(&h)), "{got:?}");
    let empty = seen_until(&mut ann, |got| charged(got) == Some(0)).await;
    assert_eq!(charged(&empty), Some(0), "{empty:?}");
    instance.shutdown().await;
}

/// How far to the east what moved came.
fn farthest(got: &[Other]) -> f64 {
    let moved = got.iter().filter_map(|o| match o {
        Other::Moved { position, .. } => Some(position.0),
        _ => None,
    });
    moved.fold(0.0, f64::max)
}

/// Shoots Bob with what Ann holds while `pvp` is off: it flies on past them, as in
/// vanilla, and they lose no health.
async fn flies_past(instance: Instance, mut ann: TestClient, mut bob: TestClient, ms: u64) {
    scene::gamerule(&instance, "pvp", false);
    // A wall behind Bob, so that what passes them stops where Ann still sees it.
    scene::fill(&instance, [10, 63, -2], [10, 68, 3], "stone");
    scene_fight::done(&instance, &mut ann).await;
    shoot(&mut ann, (EAST, -2.0), ms).await;
    let flown = others_until(&mut ann, |got| farthest(got) > 8.0).await;
    let far = farthest(&flown);
    assert!(far > 8.0, "{far}: {flown:?}");
    no_fight_for(&mut bob, 300, |f| matches!(f, Fought::Health(_))).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn pvp_off_lets_an_arrow_fly_past_a_player() {
    let (instance, ann, bob) = archers().await;
    flies_past(instance, ann, bob, 1300).await;
}

#[tokio::test]
async fn pvp_off_lets_a_trident_fly_past_a_player() {
    let (instance, ann, bob) = trident().await;
    flies_past(instance, ann, bob, 700).await;
}
