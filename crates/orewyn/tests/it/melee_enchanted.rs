//! What the enchantments on held and worn items do in a fight (issue #663).

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use orewyn::tools::testclient::protocol::generated::play::serverbound::SetCreativeModeSlot;
use orewyn::tools::testclient::protocol::generated::types::{
    DataComponent, EnchantmentLevel, UntrustedComponentPatch, UntrustedItemStack,
};
use orewyn::tools::testclient::protocol::{Delimited, Patch, VarInt};
use orewyn::tools::testclient::{Fought, TestClient};

use crate::common::building::{item as item_id, start, world};
use crate::melee::{Duel, duel, duel_on, fought, health};

/// Numbers in the enchantment registry.
const FIRE_ASPECT: i32 = 10;
const PROTECTION: i32 = 28;
const SHARPNESS: i32 = 33;
const THORNS: i32 = 39;

/// Slots of the player's own window.
const CHEST: i16 = 6;
const HELD: i16 = 36;

/// Gives `who` the item with one enchantment, in a slot of its window.
pub(crate) async fn equip(
    d: &mut Duel,
    who: &str,
    slot: i16,
    name: &str,
    enchantment: i32,
    level: i32,
) {
    let levels = vec![EnchantmentLevel {
        enchantment: VarInt(enchantment),
        level: VarInt(level),
    }];
    let component = DataComponent::Enchantments {
        value: levels.try_into().unwrap(),
    };
    give(d, who, slot, name, component).await;
}

/// Gives `who` the item with one component, in a slot of its window.
pub(crate) async fn give(d: &mut Duel, who: &str, slot: i16, name: &str, component: DataComponent) {
    d.instance.command(&format!("gamemode creative {who}"));
    let client: &mut TestClient = if who == "Ann" { &mut d.ann } else { &mut d.bob };
    client
        .fought_for(std::time::Duration::from_millis(300))
        .await
        .unwrap();
    client
        .send_packet(&SetCreativeModeSlot {
            slot,
            item: UntrustedItemStack::Stack {
                count: VarInt(1),
                item: VarInt(item_id(name)),
                components: UntrustedComponentPatch {
                    changes: Patch {
                        added: vec![Delimited(component)],
                        removed: Vec::new(),
                    },
                },
            },
        })
        .await
        .unwrap();
    client
        .fought_for(std::time::Duration::from_millis(300))
        .await
        .unwrap();
    d.instance.command(&format!("gamemode survival {who}"));
}

/// Ann swings once her cooldown is full; what both are told.
async fn hit(d: &mut Duel) -> (Vec<Fought>, Vec<Fought>) {
    fought(&mut d.ann).await;
    fought(&mut d.bob).await;
    d.ann.attack(d.bob_seen).await.unwrap();
    let bob = fought(&mut d.bob).await;
    (fought(&mut d.ann).await, bob)
}

fn assert_health(got: &[Fought], expected: f32) {
    let first = health(got).first().copied();
    assert!(
        first.is_some_and(|h| (h - expected).abs() < 0.01),
        "expected {expected}: {got:?}"
    );
}

#[tokio::test]
async fn sharpness_adds_damage() {
    let mut d = duel("").await;
    equip(&mut d, "Ann", HELD, "diamond_sword", SHARPNESS, 5).await;
    let (_, bob) = hit(&mut d).await;
    // 7 of the sword and 3 of Sharpness V.
    assert_health(&bob, 10.0);
    d.instance.shutdown().await;
}

#[tokio::test]
async fn protection_takes_damage_away() {
    let mut d = duel("").await;
    equip(&mut d, "Ann", HELD, "diamond_sword", SHARPNESS, 0).await;
    // An elytra has no armour points, so only the enchantment counts: 10 of 25 parts.
    equip(&mut d, "Bob", CHEST, "elytra", PROTECTION, 10).await;
    let (_, bob) = hit(&mut d).await;
    assert_health(&bob, 20.0 - 7.0 * 0.6);
    d.instance.shutdown().await;
}

#[tokio::test]
async fn fire_aspect_burns_and_thorns_hurts_back() {
    // Fire only burns where the world has blocks.
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut d = duel_on(instance, 63.0).await;
    equip(&mut d, "Ann", HELD, "diamond_sword", FIRE_ASPECT, 2).await;
    // A level that returns every hit.
    equip(&mut d, "Bob", CHEST, "elytra", THORNS, 10).await;
    let (ann, bob) = hit(&mut d).await;
    assert_health(&bob, 13.0);
    let returned = health(&ann).first().copied();
    assert!(
        returned.is_some_and(|h| (15.0..=19.0).contains(&h)),
        "{ann:?}"
    );
    let later = d
        .bob
        .fought_for(std::time::Duration::from_millis(2_500))
        .await
        .unwrap();
    assert!(health(&later).iter().any(|h| *h < 13.0), "{later:?}");
    d.instance.shutdown().await;
}
