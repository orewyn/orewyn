//! What the enchantments on a thrown trident do (issue #667), and what a thrower who went to
//! another world still gets from what they threw (issue #3987).

use crate::common::answers::up_to_now;
use crate::common::fights::no_fight_for;
use crate::common::scene;
use crate::common::worlds::{entity_kind, fought_until, others_until};
use orewyn::instance::Instance;
use orewyn::tools::testclient::{Fought, Other, TestClient};

use crate::bows::shoot;
use crate::common;
use crate::enchanted_tools::{UNBREAKING, ann, equip};
use crate::potions::{hold, throw};
use common::building::{HOTBAR, handled, joined, passes, world};
use common::inventory::Player;
use common::worlds::next_seen;

/// Numbers in the enchantment registry.
const LOYALTY: i32 = 19;
const RIPTIDE: i32 = 32;

/// The first hotbar slot in the player's window.
const HAND: i16 = 36;

async fn pair(enchantment: (i32, i32), bob_at: f64) -> (Instance, Player, TestClient) {
    let instance = scene::start(&world("survival", 0.5, None), "stone").await;
    let mut ann = ann(&instance).await;
    let mut bob = joined(&instance, "Bob").await;
    ann.client.move_to(0.5, 63.0, 0.5).await.unwrap();
    bob.move_to(bob_at, 63.0, 0.5).await.unwrap();
    handled(&mut bob).await;
    equip(&instance, &mut ann, HAND, "trident", enchantment, 0).await;
    // Ann is back in survival before she throws.
    up_to_now(&instance, &mut ann.client).await;
    (instance, ann, bob)
}

/// Takes in one thing at a time until the hand is empty: a busy machine may get the throw
/// and the return at once.
async fn leaves_the_hand(ann: &mut Player) {
    while ann.own.at(36).is_some() {
        let seen = next_seen(&mut ann.client).await;
        ann.take(vec![seen]);
    }
}

#[tokio::test]
async fn a_trident_with_loyalty_comes_back() {
    let (instance, mut ann, _bob) = pair((LOYALTY, 3), -6.5).await;
    // Level to the east, so it lands out of reach yet inside the simulated chunks, past which
    // nothing moves it and it could not come back.
    shoot(&mut ann.client, (-90.0, 0.0), 700).await;
    leaves_the_hand(&mut ann).await;
    ann.until(|a| a.own.at(36).is_some()).await;
    assert_eq!(ann.own.at(36).map(|s| s.damage), Some(1), "{:?}", ann.own);
    instance.shutdown().await;
}

#[tokio::test]
async fn unbreaking_spares_a_thrown_trident() {
    // At this level a throw wears one time in 256, so three in a row all but never do.
    let (instance, mut ann, _bob) = pair((UNBREAKING, 255), -6.5).await;
    for _ in 0..3 {
        // Into the floor at her feet, from where she picks it up again.
        shoot(&mut ann.client, (180.0, 80.0), 700).await;
        leaves_the_hand(&mut ann).await;
        ann.until(|a| a.own.at(36).is_some()).await;
    }
    let damage = ann.own.at(36).map(|s| s.damage);
    assert!(damage < Some(3), "{:?}", ann.own);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_riptide_trident_carries_its_thrower_into_others_in_water_only() {
    let (instance, mut ann, mut bob) = pair((RIPTIDE, 1), 1.0).await;
    shoot(&mut ann.client, (-90.0, 0.0), 700).await;
    handled(&mut ann.client).await;
    no_fight_for(&mut bob, 600, |f| matches!(f, Fought::Health(_))).await;

    scene::block(&instance, [0, 63, 0], "water");
    passes(&mut ann.client, [0, 63, 0], "water").await;
    shoot(&mut ann.client, (-90.0, 0.0), 700).await;
    let hit = Fought::Health(12.0);
    let wet = fought_until(&mut bob, |got| got.contains(&hit)).await;
    assert!(wet.contains(&hit), "{wet:?}");
    // It stayed in the hand and wore.
    let wore = |a: &Player| a.own.at(36).map(|s| s.damage) == Some(1);
    ann.until(wore).await;
    ann.stays(300, wore).await;
    instance.shutdown().await;
}

/// Two worlds, of which players join the first.
async fn two_worlds() -> Instance {
    let first = world("survival", 0.5, None)
        .replace("[worlds]\n", "[worlds]\ndefault = \"orewyn:world\"\n");
    let other = "[worlds.\"orewyn:other\"]\ngame-mode = \"survival\"\ngenerator = \"test:flat\"\n\
                 spawn = [0.5, 63.0, 0.5]\n";
    scene::start(&(first + other), "stone").await
}

/// Takes Ann to the other world.
async fn leave(instance: &Instance, ann: &mut TestClient) {
    handled(ann).await;
    let other = scene::In(instance, "orewyn:other");
    scene::teleport(&other, "Ann", [0.5, 63.0, 0.5]);
}

#[tokio::test]
async fn the_trident_of_a_thrower_in_another_world_drops() {
    let instance = two_worlds().await;
    let mut ann = ann(&instance).await;
    let mut bob = joined(&instance, "Bob").await;
    ann.client.move_to(0.5, 63.0, 0.5).await.unwrap();
    bob.move_to(-6.5, 63.0, 0.5).await.unwrap();
    equip(&instance, &mut ann, 36, "trident", (LOYALTY, 3), 0).await;
    shoot(&mut ann.client, (-90.0, 0.0), 700).await;
    leave(&instance, &mut ann.client).await;
    let item = entity_kind("item");
    let dropped = |got: &[Other]| {
        got.iter()
            .any(|o| matches!(o, Other::Spawned { kind, .. } if *kind == item))
    };
    let got = others_until(&mut bob, dropped).await;
    assert!(dropped(&got), "no dropped trident: {got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_cloud_credits_a_thrower_in_another_world() {
    let instance = two_worlds().await;
    let mut ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    // Close enough to stay in the cloud, which shrinks with each of its blows.
    bob.move_to(1.5, 63.0, 0.5).await.unwrap();
    hold(
        &instance,
        &mut ann,
        HOTBAR,
        "lingering_potion",
        "strong_harming",
    )
    .await;
    // At her feet. The cloud waits half a second, and she is gone by then.
    throw(&mut ann, (0.0, 90.0)).await;
    leave(&instance, &mut ann).await;
    let credited = |f: &Fought| matches!(f, Fought::Died(m) if m.starts_with("death.attack.indirectMagic") && m.contains("Ann"));
    let got = fought_until(&mut bob, |got| got.iter().any(credited)).await;
    assert!(got.iter().any(credited), "{got:?}");
    instance.shutdown().await;
}
