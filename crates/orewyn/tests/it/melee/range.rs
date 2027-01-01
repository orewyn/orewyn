//! How far an attack reaches: vanilla's margin, and what the held item says (issue #1490).

use crate::common::building::handled;
use crate::common::fights::no_fight_for;
use crate::common::scene;
use orewyn::tools::testclient::protocol::generated::types::{
    AttackRange, AttributeDisplay, AttributeModifierEntry, AttributeOperation, DataComponent,
    EquipmentSlotGroup,
};
use orewyn::tools::testclient::protocol::{Identifier, VarInt};
use orewyn::tools::testclient::{Fought, Other};

use super::{Duel, duel, health, hurt, is_at, is_health, still_cow};
use crate::common::building::{joined, registry_id};
use crate::common::worlds::others_until;
use crate::melee_enchanted::give;
use crate::mobs_hurt::config;

/// The first hotbar slot in the player's window.
const HELD: i16 = 36;

/// Ann, holding a sword with `component`, swings at Bob at `x`.
async fn swing_at(x: f64, component: Option<DataComponent>) -> Duel {
    let mut d = duel("").await;
    if let Some(component) = component {
        give(&mut d, "Ann", HELD, "diamond_sword", component).await;
    }
    move_bob(&mut d, x).await;
    d.ann.attack(d.bob_seen).await.unwrap();
    d
}

async fn hits_at(x: f64, component: Option<DataComponent>) {
    let mut d = swing_at(x, component).await;
    let got: Vec<Fought> = hurt(&mut d.bob).await;
    assert!(!health(&got).is_empty(), "{got:?}");
    d.instance.shutdown().await;
}

async fn misses_at(x: f64, component: Option<DataComponent>) {
    let mut d = swing_at(x, component).await;
    handled(&mut d.ann).await;
    no_fight_for(&mut d.bob, 600, is_health).await;
    d.instance.shutdown().await;
}

async fn move_bob(d: &mut Duel, x: f64) {
    d.bob.move_to(x, 64.0, 0.5).await.unwrap();
    let bob = d.bob_seen;
    others_until(&mut d.ann, |got| is_at(got, bob, x)).await;
}

pub(super) fn longer_reach(amount: f64) -> DataComponent {
    let entry = AttributeModifierEntry {
        attribute: VarInt(registry_id("attribute", "entity_interaction_range")),
        id: Identifier::new("test:long").unwrap(),
        amount,
        operation: AttributeOperation::AddValue,
        slot: EquipmentSlotGroup::Mainhand,
        display: AttributeDisplay::Default,
    };
    DataComponent::AttributeModifiers {
        value: vec![entry].try_into().unwrap(),
    }
}

fn attack_range(max_reach: f32) -> DataComponent {
    DataComponent::AttackRange {
        value: AttackRange {
            min_reach: 0.0,
            max_reach,
            min_creative_reach: 0.0,
            max_creative_reach: max_reach,
            hitbox_margin: 0.0,
            mob_factor: 1.0,
        },
    }
}

#[tokio::test]
async fn a_target_that_fled_past_the_clients_range_is_hit() {
    // The box is 4.7 from the eyes: past the range of 3, within vanilla's margin.
    Box::pin(hits_at(5.5, None)).await;
}

#[tokio::test]
async fn an_attribute_modifier_of_the_held_item_adds_to_the_range() {
    Box::pin(hits_at(8.5, Some(longer_reach(4.0)))).await;
}

#[tokio::test]
async fn the_attack_range_of_the_held_item_counts() {
    Box::pin(hits_at(8.5, Some(attack_range(6.0)))).await;
    // Half a block and the margin of 3.
    Box::pin(misses_at(5.5, Some(attack_range(0.5)))).await;
}

#[tokio::test]
async fn a_hit_on_a_mob_has_the_same_margin() {
    let instance = scene::start(&config(None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let cow = still_cow(&instance, &mut ann).await;
    ann.attack(cow).await.unwrap();
    let damaged = Other::Damaged(cow);
    let seen = others_until(&mut ann, |got| got.contains(&damaged)).await;
    assert!(seen.contains(&damaged), "{seen:?}");
    instance.shutdown().await;
}
