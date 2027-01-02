//! What the enchantments on a bow and a crossbow do (issue #666).

use crate::common::scene;
use crate::common::worlds::{fought_until, no_others_for, stays};
use crate::environment::watch;
use orewyn::instance::Instance;
use orewyn::protocol::generated::types::{BlockFace, InteractionHand, PlayerActionKind};
use orewyn::tools::testclient::{Fought, Other, TestClient};

use crate::bows::shoot;
use crate::common;
use crate::enchanted_tools::{ann, equip};
use common::building::{handled, joined, passes, world};
use common::inventory::Player;
use common::worlds::others_until;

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
    let instance = scene::start(&world("survival", 0.5, None), "stone").await;
    let mut ann = ann(&instance).await;
    let mut bob = joined(&instance, "Bob").await;
    ann.client.move_to(0.5, 63.0, 0.5).await.unwrap();
    bob.move_to(6.5, 63.0, 0.5).await.unwrap();
    handled(&mut bob).await;
    equip(&instance, &mut ann, HAND, weapon, enchantment, 0).await;
    scene::stack(&instance, "Ann", "arrow 1");
    ann.until(|a| a.own.at(37).is_some()).await;
    (instance, ann, bob)
}

fn health(got: &[Fought]) -> Vec<f32> {
    let health = |f: &Fought| match f {
        Fought::Health(h) => Some(*h),
        _ => None,
    };
    got.iter().filter_map(health).collect()
}

fn hit(got: &[Fought]) -> bool {
    !health(got).is_empty()
}

fn pushed(f: &Fought) -> bool {
    matches!(f, Fought::Velocity { velocity, .. } if velocity.0 > 1.0)
}

/// How many things that are no player came into view.
fn spawned(got: &[Other]) -> usize {
    got.iter().filter(|o| thing(o)).count()
}

fn thing(o: &Other) -> bool {
    matches!(o, Other::Spawned { .. })
}

/// Whether some of the powder snow is gone.
fn melted(client: &TestClient) -> bool {
    let air = |x, y| client.block_at(x, y, 0) == client.block_at(x, 70, 0);
    (2..=4).any(|x| (63..=65).any(|y| air(x, y)))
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
    let got = fought_until(&mut bob, hit).await;
    // A full draw without it leaves at least 9 health; with level 5 at most 5.
    assert!(health(&got).first().is_some_and(|h| *h <= 5.0), "{got:?}");
    instance.shutdown().await;

    let (instance, mut ann, mut bob) = pair("bow", (PUNCH, 2)).await;
    shoot(&mut ann.client, EAST, 1300).await;
    let got = fought_until(&mut bob, |got| got.iter().any(pushed)).await;
    assert!(got.iter().any(pushed), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_flame_arrow_sets_alight_and_infinity_keeps_the_arrow() {
    let (instance, mut ann, mut bob) = pair("bow", (FLAME, 1)).await;
    shoot(&mut ann.client, EAST, 1300).await;
    // The hit and then the burning.
    let got = fought_until(&mut bob, |got| health(got).len() >= 2).await;
    assert!(health(&got).len() >= 2, "{got:?}");
    instance.shutdown().await;

    let (instance, mut ann, mut bob) = pair("bow", (INFINITY, 1)).await;
    shoot(&mut ann.client, EAST, 1300).await;
    // The hit says that the arrow was shot.
    let got = fought_until(&mut bob, hit).await;
    assert!(hit(&got), "{got:?}");
    let kept = |a: &Player| a.own.at(37).map(|s| s.count) == Some(1);
    ann.stays(800, kept).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn powder_snow_puts_a_flame_arrow_out_and_stays() {
    let (instance, mut ann, mut bob) = pair("bow", (FLAME, 1)).await;
    scene::fill(&instance, [2, 63, 0], [4, 65, 0], "powder_snow");
    passes(&mut ann.client, [2, 63, 0], "powder_snow").await;
    passes(&mut ann.client, [4, 65, 0], "powder_snow").await;
    shoot(&mut ann.client, EAST, 1300).await;
    let mut got = fought_until(&mut bob, hit).await;
    got.extend(watch(&mut bob, 600).await);
    assert!(!got.contains(&Fought::Burning(true)), "{got:?}");
    stays(&mut ann.client, 500, |c| !melted(c)).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn multishot_loads_and_shoots_three_arrows() {
    let (instance, mut ann, mut bob) = pair("crossbow", (MULTISHOT, 1)).await;
    crossbow(&mut ann, 1600).await;
    let got = others_until(&mut bob, |got| spawned(got) >= 3).await;
    assert_eq!(spawned(&got), 3, "{got:?}");
    no_others_for(&mut bob, 600, thing).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn quick_charge_loads_sooner() {
    let (instance, mut ann, mut bob) = pair("crossbow", (QUICK_CHARGE, 3)).await;
    // Level 3 loads in 10 ticks; without it a crossbow needs 25.
    crossbow(&mut ann, 800).await;
    let got = fought_until(&mut bob, hit).await;
    assert!(hit(&got), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_piercing_arrow_hurts_two_players_in_a_row() {
    let (instance, mut ann, mut bob) = pair("crossbow", (PIERCING, 1)).await;
    let mut carl = joined(&instance, "Carl").await;
    carl.move_to(9.5, 63.0, 0.5).await.unwrap();
    handled(&mut carl).await;
    crossbow(&mut ann, 1600).await;
    let (first, second) = tokio::join!(fought_until(&mut bob, hit), fought_until(&mut carl, hit));
    assert!(hit(&first), "{first:?}");
    assert!(hit(&second), "{second:?}");
    instance.shutdown().await;
}
