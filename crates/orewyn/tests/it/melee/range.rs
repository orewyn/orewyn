//! How far an attack reaches: vanilla's margin, and what the held item says (issue #1490).

use std::time::Duration;

use orewyn::tools::testclient::Other;
use orewyn::tools::testclient::protocol::generated::types::{
    AttackRange, AttributeDisplay, AttributeModifierEntry, AttributeOperation, DataComponent,
    EquipmentSlotGroup,
};
use orewyn::tools::testclient::protocol::{Identifier, VarInt};

use super::{Duel, duel, fought, health};
use crate::common::building::{joined, registry_id, start, world};
use crate::melee_enchanted::give;
use crate::mobs_hurt::{next, spawned};

/// The first hotbar slot in the player's window.
const HELD: i16 = 36;

/// Ann, holding a sword with `component`, hits Bob at `x`. What Bob's health says.
async fn hit_at(x: f64, component: Option<DataComponent>) -> Vec<f32> {
    let mut d = duel("").await;
    if let Some(component) = component {
        give(&mut d, "Ann", HELD, "diamond_sword", component).await;
    }
    move_bob(&mut d, x).await;
    d.ann.attack(d.bob_seen).await.unwrap();
    let left = health(&fought(&mut d.bob).await);
    d.instance.shutdown().await;
    left
}

async fn move_bob(d: &mut Duel, x: f64) {
    d.bob.move_to(x, 64.0, 0.5).await.unwrap();
    d.ann.others_for(Duration::from_millis(300)).await.unwrap();
    fought(&mut d.bob).await;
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
    assert!(!hit_at(5.5, None).await.is_empty());
}

#[tokio::test]
async fn an_attribute_modifier_of_the_held_item_adds_to_the_range() {
    assert!(!hit_at(8.5, Some(longer_reach(4.0))).await.is_empty());
}

#[tokio::test]
async fn the_attack_range_of_the_held_item_counts() {
    assert!(!hit_at(8.5, Some(attack_range(6.0))).await.is_empty());
    // Half a block and the margin of 3.
    assert!(hit_at(5.5, Some(attack_range(0.5))).await.is_empty());
}

#[tokio::test]
async fn a_hit_on_a_mob_has_the_same_margin() {
    // With no mobs provider the cow stays where it is summoned.
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("summon cow 5.5 63 0.5");
    let seen = next(&mut ann, |s| !spawned(s, "cow").is_empty()).await;
    let cow = spawned(&seen, "cow")[0];
    ann.attack(cow).await.unwrap();
    let seen = ann.others_for(Duration::from_millis(600)).await.unwrap();
    assert!(seen.contains(&Other::Damaged(cow)), "{seen:?}");
    instance.shutdown().await;
}
