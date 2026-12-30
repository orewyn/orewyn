//! What the enchantments on held and worn items do in a fight (issue #663).

use crate::common::answers::command_seen;
use crate::common::building::handled;
use crate::common::fights::fought_for_ticks;
use crate::common::worlds::fought_until;
use orewyn::tools::testclient::protocol::generated::play::serverbound::SetCreativeModeSlot;
use orewyn::tools::testclient::protocol::generated::types::{
    DataComponent, EnchantmentLevel, UntrustedComponentPatch, UntrustedItemStack,
};
use orewyn::tools::testclient::protocol::{Delimited, Patch, VarInt};
use orewyn::tools::testclient::{Fought, TestClient};

use crate::common::building::{item as item_id, start, world};
use crate::melee::{Duel, duel, duel_on, health, hurt, rest};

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
    let client: &mut TestClient = if who == "Ann" { &mut d.ann } else { &mut d.bob };
    let creative = format!("gamemode creative {who}");
    command_seen(&d.instance, client, &creative).await;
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
    handled(client).await;
    let survival = format!("gamemode survival {who}");
    command_seen(&d.instance, client, &survival).await;
    // The item's cooldown starts over when it comes into the hand.
    fought_for_ticks(&d.instance, client, 14).await;
}

/// Ann swings once her cooldown is full; what Bob is told.
async fn hit(d: &mut Duel) -> Vec<Fought> {
    rest(d, 30).await;
    d.ann.attack(d.bob_seen).await.unwrap();
    hurt(&mut d.bob).await
}

pub(crate) fn assert_health(got: &[Fought], expected: f32) {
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
    let bob = hit(&mut d).await;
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
    let bob = hit(&mut d).await;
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
    let bob = hit(&mut d).await;
    assert_health(&bob, 13.0);
    let ann = hurt(&mut d.ann).await;
    let returned = health(&ann).first().copied();
    assert!(
        returned.is_some_and(|h| (15.0..=19.0).contains(&h)),
        "{ann:?}"
    );
    let burnt = |got: &[Fought]| health(got).iter().any(|h| *h < 13.0);
    let mut later = bob;
    if !burnt(&later) {
        later.extend(fought_until(&mut d.bob, burnt).await);
    }
    assert!(burnt(&later), "{later:?}");
    d.instance.shutdown().await;
}
