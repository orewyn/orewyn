//! What a fight leaves behind: worn shields and armour, and the health that a player keeps
//! over a rejoin (issue #578).

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use std::time::Duration;

use orewyn::tools::testclient::protocol::generated::types::InteractionHand;

use crate::common::building::{start, world};
use crate::common::inventory::Player;
use crate::common::worlds::join;
use crate::melee::{Duel, duel, duel_on, fought, health};
use crate::melee_enchanted::equip;

/// Numbers in the enchantment registry.
const SHARPNESS: i32 = 33;
const THORNS: i32 = 39;

/// Slots of the player's own window.
const CHEST: i16 = 6;
const HELD: i16 = 36;
const OFF_HAND: i16 = 45;

/// Ann hits Bob once. How worn what Bob has in `slot` is then.
async fn wear_of_bob(d: Duel, slot: usize) -> Option<i32> {
    let Duel {
        instance,
        mut ann,
        bob,
        bob_seen,
        ..
    } = d;
    ann.attack(bob_seen).await.unwrap();
    let mut bob = Player::new(bob);
    bob.wait(600).await;
    instance.shutdown().await;
    bob.own.at(slot).map(|s| s.damage)
}

#[tokio::test]
async fn a_blocked_hit_costs_the_shield_durability() {
    let mut d = duel("", "").await;
    equip(&mut d, "Ann", HELD, "diamond_sword", SHARPNESS, 0).await;
    equip(&mut d, "Bob", OFF_HAND, "shield", SHARPNESS, 0).await;
    // Towards Ann.
    d.bob.look(90.0, 0.0).await.unwrap();
    d.bob
        .use_item(InteractionHand::OffHand, (90.0, 0.0), 1)
        .await
        .unwrap();
    fought(&mut d.bob).await;
    // One, and the 7 that it stopped.
    assert_eq!(wear_of_bob(d, 45).await, Some(8));
}

#[tokio::test]
async fn a_hit_wears_the_armour_by_a_quarter_of_it() {
    let mut d = duel("", "").await;
    equip(&mut d, "Ann", HELD, "diamond_sword", SHARPNESS, 5).await;
    equip(&mut d, "Bob", CHEST, "iron_chestplate", SHARPNESS, 0).await;
    fought(&mut d.ann).await;
    // A quarter of 10, rounded down.
    assert_eq!(wear_of_bob(d, 6).await, Some(2));
}

#[tokio::test]
async fn thorns_costs_the_piece_that_hurts_back() {
    let mut d = duel("", "").await;
    // A level that returns every hit, on a piece that is no armour.
    equip(&mut d, "Bob", CHEST, "elytra", THORNS, 10).await;
    assert_eq!(wear_of_bob(d, 6).await, Some(2));
}

#[tokio::test]
async fn a_player_comes_back_with_the_health_it_left_with() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world");
    let instance = start(&world("survival", 0.5, Some(&path)), "stone").await;
    let mut d = duel_on(instance, 63.0).await;
    d.ann.attack(d.bob_seen).await.unwrap();
    assert_eq!(health(&fought(&mut d.bob).await), [19.0]);
    let Duel { instance, bob, .. } = d;
    drop(bob);
    tokio::time::sleep(Duration::from_millis(500)).await;
    let (mut bob, _) = join(&instance, "Bob").await;
    let got = fought(&mut bob).await;
    assert_eq!(health(&got).last(), Some(&19.0), "{got:?}");
    instance.shutdown().await;
}
