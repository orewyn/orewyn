//! Players throw splash and lingering potions, and clients see their effects (issue #645).

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::protocol::PrefixedVec;
use orewyn::protocol::VarInt;
use orewyn::protocol::generated::types::{DataComponent, InteractionHand, PotionContents};
use orewyn::tools::testclient::{Effected, Fought, Other, TestClient};

use crate::common;
use common::building::{HOTBAR, item, joined, registry_id, start, world};
use common::worlds::entity_kind;

// IDs in vanilla's mob effect registry.
const SPEED: i32 = 0;
/// Looks down, so that the potion bursts at the thrower's feet.
const DOWN: (f32, f32) = (0.0, 90.0);

/// Ann with a potion of `potion` in her hand, and Bob two blocks to the east.
async fn pair(kind: &str, potion: &str) -> (Instance, TestClient, TestClient) {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    bob.move_to(2.5, 63.0, 0.5).await.unwrap();
    instance.command("gamemode creative Ann");
    ann.others_for(Duration::from_millis(300)).await.unwrap();
    let contents = DataComponent::PotionContents {
        value: PotionContents {
            potion: Some(VarInt(registry_id("potion", potion))),
            custom_color: None,
            custom_effects: PrefixedVec::default(),
            custom_name: None,
        },
    };
    ann.set_creative_stack(HOTBAR, item(kind), 1, vec![contents])
        .await
        .unwrap();
    // Before the mode changes back, the slot has to be filled.
    ann.others_for(Duration::from_millis(300)).await.unwrap();
    instance.command("gamemode survival Ann");
    ann.others_for(Duration::from_millis(300)).await.unwrap();
    bob.others_for(Duration::from_millis(100)).await.unwrap();
    (instance, ann, bob)
}

async fn throw(client: &mut TestClient, look: (f32, f32)) {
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

#[tokio::test]
async fn a_splash_gives_its_effect_by_distance() {
    let (instance, mut ann, mut bob) = pair("splash_potion", "swiftness").await;
    throw(&mut ann, DOWN).await;
    let near = ann.effected_for(Duration::from_millis(600)).await.unwrap();
    let far = bob.effected_for(Duration::from_millis(200)).await.unwrap();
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
    let got = bob.fought_for(Duration::from_millis(600)).await.unwrap();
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
    let got = bob.others_for(Duration::from_millis(400)).await.unwrap();
    let cloud = entity_kind("area_effect_cloud");
    let seen = got
        .iter()
        .any(|o| matches!(o, Other::Spawned { kind, .. } if *kind == cloud));
    assert!(seen, "no cloud: {got:?}");
    // It waits half a second before it gives anything.
    let got = ann.effected_for(Duration::from_millis(1200)).await.unwrap();
    assert_eq!(speed(&got), Some((0, 900)), "{got:?}");
    instance.shutdown().await;
}
