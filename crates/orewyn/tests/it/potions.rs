//! Players throw and drink potions, and clients see their effects (issues #645 and #790).

mod deaths;
pub(crate) mod mobs;
/// Water bottles and the mobs that water hurts.
mod water;

use crate::common::clock::InGame;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::protocol::PrefixedVec;
use orewyn::protocol::VarInt;
use orewyn::protocol::generated::types::{DataComponent, InteractionHand, PotionContents};
use orewyn::tools::testclient::{Effected, Fought, Other, TestClient};

use crate::common;
use common::building::{HOTBAR, item, joined, registry_id, start, world};
use common::inventory::{Player, some};
use common::worlds::entity_kind;

// IDs in vanilla's mob effect registry.
const SPEED: i32 = 0;
/// Looks down, so that the potion bursts at the thrower's feet.
const DOWN: (f32, f32) = (0.0, 90.0);

/// Puts a potion of `potion` into `slot` of Ann, who is in survival afterwards.
pub(crate) async fn hold(
    instance: &Instance,
    ann: &mut TestClient,
    slot: i16,
    kind: &str,
    potion: &str,
) {
    hold_with(instance, ann, slot, kind, potion_of(potion)).await;
}

/// The contents of an item that holds `potion`.
pub(crate) fn potion_of(potion: &str) -> DataComponent {
    DataComponent::PotionContents {
        value: PotionContents {
            potion: Some(VarInt(registry_id("potion", potion))),
            custom_color: None,
            custom_effects: PrefixedVec::default(),
            custom_name: None,
        },
    }
}

/// Puts a potion item with `contents` into `slot` of Ann, who is in survival afterwards.
pub(crate) async fn hold_with(
    instance: &Instance,
    ann: &mut TestClient,
    slot: i16,
    kind: &str,
    contents: DataComponent,
) {
    instance.command("gamemode creative Ann");
    ann.others_in(Duration::from_millis(300)).await.unwrap();
    ann.set_creative_stack(slot, item(kind), 1, vec![contents])
        .await
        .unwrap();
    // Before the mode changes back, the slot has to be filled.
    ann.others_in(Duration::from_millis(300)).await.unwrap();
    instance.command("gamemode survival Ann");
    ann.others_in(Duration::from_millis(300)).await.unwrap();
}

/// Ann with a potion of `potion` in her hand, and Bob two blocks to the east.
async fn pair(kind: &str, potion: &str) -> (Instance, TestClient, TestClient) {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    bob.move_to(2.5, 63.0, 0.5).await.unwrap();
    hold(&instance, &mut ann, HOTBAR, kind, potion).await;
    bob.others_in(Duration::from_millis(100)).await.unwrap();
    (instance, ann, bob)
}

pub(crate) async fn throw(client: &mut TestClient, look: (f32, f32)) {
    client
        .use_item(InteractionHand::MainHand, look, 1)
        .await
        .unwrap();
}

fn speed(got: &[Effected]) -> Option<(i32, i32)> {
    got.iter().find_map(|e| match *e {
        Effected::Started {
            effect: SPEED,
            amplifier,
            duration,
            ..
        } => Some((amplifier, duration)),
        _ => None,
    })
}

/// Ann drinks what she holds: the effects and the vitals that she sees.
async fn drink(ann: &mut TestClient) -> (Vec<Effected>, Vec<Fought>) {
    ann.use_item(InteractionHand::MainHand, (0.0, 0.0), 1)
        .await
        .unwrap();
    // Drinking takes 32 ticks.
    let effected = ann.effected_in(Duration::from_millis(2500)).await.unwrap();
    let fought = ann.fought_in(Duration::from_millis(100)).await.unwrap();
    (effected, fought)
}

#[tokio::test]
async fn a_drunk_potion_gives_its_full_effect() {
    let (instance, mut ann, _bob) = pair("potion", "swiftness").await;
    let (got, _) = drink(&mut ann).await;
    assert_eq!(speed(&got), Some((0, 3600)), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_drunk_potion_leaves_a_glass_bottle() {
    let (instance, ann, _bob) = pair("potion", "water").await;
    let mut ann = Player::new(ann);
    ann.client
        .use_item(InteractionHand::MainHand, (0.0, 0.0), 1)
        .await
        .unwrap();
    ann.wait(2500).await;
    let slot = usize::try_from(HOTBAR).unwrap();
    let held = ann.own.at(slot);
    assert_eq!(held, some("glass_bottle", 1), "{held:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_drunk_potion_of_harming_hurts() {
    let (instance, mut ann, _bob) = pair("potion", "harming").await;
    ann.use_item(InteractionHand::MainHand, (0.0, 0.0), 1)
        .await
        .unwrap();
    let got = ann.fought_in(Duration::from_millis(2500)).await.unwrap();
    assert!(got.contains(&Fought::Health(14.0)), "{got:?}");
    assert!(got.contains(&Fought::Consumed), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_drink_that_kills_leaves_no_bottle_with_the_dead() {
    let (instance, mut ann, _bob) = pair("potion", "strong_harming").await;
    hold(&instance, &mut ann, HOTBAR + 1, "potion", "strong_harming").await;
    let mut ann = Player::new(ann);
    // Twelve damage each: the second one kills, and empties the inventory.
    for (slot, sequence) in [(0, 1), (1, 2)] {
        ann.client.select_slot(slot).await.unwrap();
        ann.client
            .use_item(InteractionHand::MainHand, (0.0, 0.0), sequence)
            .await
            .unwrap();
        ann.wait(2500).await;
    }
    assert_eq!(ann.own.total(item("glass_bottle")), 0, "{:?}", ann.own);
    assert_eq!(ann.own.total(item("potion")), 0, "{:?}", ann.own);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_splash_gives_its_effect_by_distance() {
    let (instance, mut ann, mut bob) = pair("splash_potion", "swiftness").await;
    throw(&mut ann, DOWN).await;
    let near = ann.effected_in(Duration::from_millis(600)).await.unwrap();
    let far = bob.effected_in(Duration::from_millis(200)).await.unwrap();
    let (_, near) = speed(&near).unwrap_or_else(|| panic!("no speed: {near:?}"));
    let (_, far) = speed(&far).unwrap_or_else(|| panic!("no speed: {far:?}"));
    // Three minutes at the middle of the splash, less further out.
    assert!((3000..=3600).contains(&near), "{near}");
    assert!((1000..near).contains(&far), "{far} {near}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_splash_of_harming_hurts() {
    let (instance, mut ann, mut bob) = pair("splash_potion", "harming").await;
    throw(&mut ann, DOWN).await;
    let got = bob.fought_in(Duration::from_millis(600)).await.unwrap();
    let health = got.iter().find_map(|f| match f {
        Fought::Health(h) => Some(*h),
        _ => None,
    });
    assert!(health.is_some_and(|h| h < 20.0 && h > 13.0), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_lingering_potion_leaves_a_cloud_that_gives_its_effect() {
    let (instance, mut ann, mut bob) = pair("lingering_potion", "swiftness").await;
    throw(&mut ann, DOWN).await;
    let got = bob.others_in(Duration::from_millis(400)).await.unwrap();
    let cloud = entity_kind("area_effect_cloud");
    let seen = got
        .iter()
        .any(|o| matches!(o, Other::Spawned { kind, .. } if *kind == cloud));
    assert!(seen, "no cloud: {got:?}");
    // It waits half a second before it gives anything.
    let got = ann.effected_in(Duration::from_millis(1200)).await.unwrap();
    assert_eq!(speed(&got), Some((0, 900)), "{got:?}");
    instance.shutdown().await;
}
