//! What the drops of vanilla tables do with entities, which the Java reference
//! cannot make without a running server.

#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "a test fails with a message"
)]

use crate::vanilla::loot::common;

use std::sync::Arc;

use orewyn::vanilla::loot::{Entity, ItemStack, LootContext, id};
use serde_json::json;

use common::{count, totals};

fn living(entity_type: &str) -> Entity<'_> {
    Entity {
        entity_type,
        living: true,
        ..Entity::default()
    }
}

fn enchanted(item: &str, enchantment: &str, level: i32) -> ItemStack {
    let mut stack = ItemStack::new(id(item), 1);
    let levels = Arc::new(json!({ enchantment: level }));
    stack.components.insert(id("enchantments"), levels);
    stack
}

#[test]
fn looting_and_fire_change_mob_drops() {
    let Some(tables) = common::tables() else {
        return;
    };
    let cow = living("minecraft:cow");
    let player = living("minecraft:player");
    let sword = enchanted("iron_sword", "minecraft:looting", 3);
    let held = [("mainhand", &sword)];
    let looter = Entity {
        equipment: &held,
        ..player
    };
    let context = |attacker, this| LootContext {
        this_entity: Some(this),
        attacker: Some(attacker),
        direct_attacker: Some(attacker),
        killed_by_player: true,
        ..LootContext::default()
    };
    let plain = totals(
        tables,
        "minecraft:entities/cow",
        &context(&player, &cow),
        200,
    );
    let with_looting = totals(
        tables,
        "minecraft:entities/cow",
        &context(&looter, &cow),
        200,
    );
    assert!(count(&with_looting, "leather") > count(&plain, "leather") + 100);
    assert_eq!(count(&plain, "cooked_beef"), 0);
    let burning = Entity {
        on_fire: true,
        ..cow
    };
    let cooked = totals(
        tables,
        "minecraft:entities/cow",
        &context(&player, &burning),
        200,
    );
    assert_eq!(count(&cooked, "beef"), 0);
    assert_eq!(count(&cooked, "cooked_beef"), count(&plain, "beef"));
}

#[test]
fn entity_damage_and_vehicle_conditions_pick_the_drops() {
    let Some(tables) = common::tables() else {
        return;
    };
    let red = [("minecraft:sheep/color", "red")];
    let sheep = Entity {
        components: &red,
        sheared: Some(false),
        ..living("minecraft:sheep")
    };
    let context = LootContext {
        this_entity: Some(&sheep),
        ..LootContext::default()
    };
    let wool = totals(tables, "minecraft:entities/sheep", &context, 20);
    assert_eq!(count(&wool, "red_wool"), 20);
    assert_eq!(count(&wool, "white_wool"), 0);

    let chicken = living("minecraft:chicken");
    let jockey = Entity {
        baby: true,
        vehicle: Some(&chicken),
        ..living("minecraft:zombie")
    };
    let context = LootContext {
        this_entity: Some(&jockey),
        killed_by_player: true,
        ..LootContext::default()
    };
    let drops = totals(tables, "minecraft:entities/zombie", &context, 3);
    assert_eq!(count(&drops, "music_disc_lava_chicken"), 3);

    let frog = living("minecraft:frog");
    let cold = [("minecraft:frog/variant", "minecraft:cold")];
    let cold_frog = Entity {
        components: &cold,
        ..frog
    };
    let small = Entity {
        size: Some(1),
        ..living("minecraft:magma_cube")
    };
    let context = LootContext {
        this_entity: Some(&small),
        attacker: Some(&cold_frog),
        damage_type: Some("minecraft:mob_attack"),
        ..LootContext::default()
    };
    let drops = totals(tables, "minecraft:entities/magma_cube", &context, 3);
    assert_eq!(count(&drops, "verdant_froglight"), 3);
}
