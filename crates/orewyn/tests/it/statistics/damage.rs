//! Damage and falls, as the statistics screen counts them (issue #586).

use orewyn::tools::testclient::protocol::generated::types::InteractionHand;

use super::Screen;
use crate::environment::stand_at;
use crate::melee::{duel, fought};
use crate::melee_enchanted::equip;

/// The off hand's slot in the player's own window.
const OFF_HAND: i16 = 45;
/// A number in the enchantment registry, given at level 0.
const UNBREAKING: i32 = 40;

#[tokio::test]
async fn a_hit_counts_for_both_players() {
    let mut d = duel("", "").await;
    d.ann.attack(d.bob_seen).await.unwrap();
    fought(&mut d.bob).await;
    let ann = Screen::ask(&mut d.ann).await;
    let bob = Screen::ask(&mut d.bob).await;
    assert_eq!(ann.custom("damage_dealt"), Some(10));
    assert_eq!(ann.custom("damage_taken"), None);
    assert_eq!(bob.custom("damage_taken"), Some(10));
    d.instance.shutdown().await;
}

#[tokio::test]
async fn what_resistance_and_absorption_take_is_counted_apart() {
    let mut d = duel("", "").await;
    d.instance.command("effect give Bob resistance 60 0");
    d.instance.command("effect give Bob absorption 60 0");
    fought(&mut d.bob).await;
    d.ann.attack(d.bob_seen).await.unwrap();
    fought(&mut d.bob).await;
    let ann = Screen::ask(&mut d.ann).await;
    let bob = Screen::ask(&mut d.bob).await;
    assert_eq!(bob.custom("damage_resisted"), Some(2));
    assert_eq!(bob.custom("damage_absorbed"), Some(8));
    assert_eq!(bob.custom("damage_taken"), None);
    // Vanilla counts the health that the target lost.
    assert_eq!(ann.custom("damage_dealt"), None);
    d.instance.shutdown().await;
}

#[tokio::test]
async fn what_a_shield_stops_is_counted() {
    let mut d = duel("", "").await;
    equip(&mut d, "Bob", OFF_HAND, "shield", UNBREAKING, 0).await;
    // Towards Ann.
    d.bob.look(90.0, 0.0).await.unwrap();
    d.bob
        .use_item(InteractionHand::OffHand, (90.0, 0.0), 1)
        .await
        .unwrap();
    fought(&mut d.bob).await;
    d.ann.attack(d.bob_seen).await.unwrap();
    fought(&mut d.bob).await;
    let bob = Screen::ask(&mut d.bob).await;
    assert_eq!(bob.custom("damage_blocked_by_shield"), Some(10));
    assert_eq!(bob.custom("damage_taken"), None);
    d.instance.shutdown().await;
}

#[tokio::test]
async fn a_fall_counts_its_height() {
    let mut d = duel("", "").await;
    stand_at(&mut d.bob, 69.0, false).await;
    // A tick of its own, or the two moves are one.
    fought(&mut d.bob).await;
    stand_at(&mut d.bob, 64.0, true).await;
    fought(&mut d.bob).await;
    let bob = Screen::ask(&mut d.bob).await;
    assert_eq!(bob.custom("fall_one_cm"), Some(500));
    assert_eq!(bob.custom("damage_taken"), Some(20));
    d.instance.shutdown().await;
}
