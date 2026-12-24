//! What the enchantments on a thrown trident do (issue #667).

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Fought, TestClient};

use crate::bows::shoot;
use crate::common;
use crate::enchanted_tools::{ann, equip};
use common::building::{joined, start, world};
use common::inventory::Player;

/// Numbers in the enchantment registry.
const LOYALTY: i32 = 19;
const RIPTIDE: i32 = 32;
const UNBREAKING: i32 = 40;

/// The first hotbar slot in the player's window.
const HAND: i16 = 36;

async fn pair(enchantment: (i32, i32), bob_at: f64) -> (Instance, Player, TestClient) {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = ann(&instance).await;
    let mut bob = joined(&instance, "Bob").await;
    ann.client.move_to(0.5, 63.0, 0.5).await.unwrap();
    bob.move_to(bob_at, 63.0, 0.5).await.unwrap();
    equip(&instance, &mut ann, HAND, "trident", enchantment, 0).await;
    (instance, ann, bob)
}

#[tokio::test]
async fn a_trident_with_loyalty_comes_back() {
    let (instance, mut ann, _bob) = pair((LOYALTY, 3), -6.5).await;
    // Level to the east, so it lands out of reach yet inside the simulated chunks, past which
    // nothing moves it and it could not come back.
    shoot(&mut ann.client, (-90.0, 0.0), 700).await;
    ann.wait(300).await;
    assert!(ann.own.at(36).is_none(), "{:?}", ann.own);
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
        ann.until(|a| a.own.at(36).is_none()).await;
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
    let dry = bob.fought_for(Duration::from_millis(600)).await.unwrap();
    assert!(
        !dry.iter().any(|f| matches!(f, Fought::Health(_))),
        "{dry:?}"
    );

    instance.command("setblock 0 63 0 water");
    ann.wait(300).await;
    shoot(&mut ann.client, (-90.0, 0.0), 700).await;
    let wet = bob.fought_for(Duration::from_millis(1000)).await.unwrap();
    assert!(wet.contains(&Fought::Health(12.0)), "{wet:?}");
    ann.wait(300).await;
    // It stayed in the hand and wore.
    assert_eq!(ann.own.at(36).map(|s| s.damage), Some(1), "{:?}", ann.own);
    instance.shutdown().await;
}
