//! The enchantments and damage types that a data pack adds, in a fight (issue #2620).

use crate::common::clock;
use crate::common::scene;
use std::time::Duration;

use orewyn::tools::testclient::Fought;

use crate::common::building::{start_plugins, world};
use crate::common::folders::pack_meta;
use crate::common::{logs, plugins};
use crate::melee::{duel_on, fought};
use crate::melee_enchanted::{assert_health, equip};
use crate::pack_content::put;

/// The numbers of the added enchantments, after vanilla's 43 and sorted by ID.
const KEEN: i32 = 43;
const WARD: i32 = 44;

/// Slots of the player's own window.
const CHEST: i16 = 6;
const HELD: i16 = 36;

fn enchantment(slots: &str, effects: &str) -> String {
    format!(
        r##"{{"description": {{"translate": "t.a"}}, "supported_items": "#minecraft:swords",
            "weight": 1, "max_level": 10, "anvil_cost": 1, "slots": ["{slots}"],
            "min_cost": {{"base": 1, "per_level_above_first": 1}},
            "max_cost": {{"base": 9, "per_level_above_first": 1}},
            "effects": {effects}}}"##
    )
}

/// An effect that adds `value` for each level.
fn adds(value: f32) -> String {
    format!(
        r#"{{"type": "minecraft:add", "value": {{"type": "minecraft:linear",
            "base": {value}, "per_level_above_first": {value}}}}}"#
    )
}

fn pack(folder: &std::path::Path) {
    pack_meta(folder, "p");
    // The `damage` of Sharpness, and two effects that no engine of the core runs.
    let keen = format!(
        r#"{{"minecraft:damage": [{{"effect": {}}}],
            "minecraft:tick": [{{"effect": {{"type": "minecraft:ignite", "duration": 1}}}}],
            "minecraft:post_attack": [{{"enchanted": "attacker", "affected": "victim",
                "effect": {{"type": "minecraft:apply_mob_effect", "to_apply": "minecraft:slowness",
                    "min_duration": 1, "max_duration": 1, "min_amplifier": 1,
                    "max_amplifier": 1}}}}]}}"#,
        adds(0.6)
    );
    put(
        folder,
        "t/enchantment/keen.json",
        &enchantment("mainhand", &keen),
    );
    // The `damage_protection` of Protection.
    let ward = format!(
        r##"{{"minecraft:damage_protection": [{{"effect": {},
            "requirements": {{"type": "minecraft:damage_source_properties", "predicate":
                {{"tags": [{{"expected": false, "id": "#minecraft:bypasses_invulnerability"}}]}}}}}}]}}"##,
        adds(1.0)
    );
    put(
        folder,
        "t/enchantment/ward.json",
        &enchantment("armor", &ward),
    );
    put(
        folder,
        "t/damage_type/zap.json",
        r#"{"message_id": "zap", "scaling": "always", "exhaustion": 30}"#,
    );
    put(
        folder,
        "minecraft/tags/damage_type/bypasses_armor.json",
        r#"{"values": ["t:zap"]}"#,
    );
}

#[tokio::test]
async fn an_added_enchantment_adds_damage_and_protects() {
    logs::capture();
    let folder = tempfile::tempdir().unwrap();
    pack(folder.path());
    let config = world("survival", 0.5, Some(folder.path()));
    let mut d = duel_on(scene::start(&config, "stone").await, 63.0).await;
    equip(&mut d, "Ann", HELD, "diamond_sword", KEEN, 5).await;
    // An elytra has no armour points, so only the enchantment counts: 10 of 25 parts.
    equip(&mut d, "Bob", CHEST, "elytra", WARD, 10).await;
    fought(&mut d.bob).await;
    d.ann.attack(d.bob_seen).await.unwrap();
    // 7 of the sword and 3 of the enchantment, of which the other takes 40 %.
    assert_health(&fought(&mut d.bob).await, 20.0 - 10.0 * 0.6);
    let left_out = "the core does not run some effects of an added enchantment";
    let effects = ["minecraft:tick", "minecraft:apply_mob_effect"];
    for effect in effects {
        assert!(
            logs::has_line(&[left_out, "enchantment/t:keen", effect]),
            "{:#?}",
            logs::lines()
        );
    }
    assert!(
        !logs::has_line(&[left_out, "t:ward"]),
        "{:#?}",
        logs::lines()
    );
    d.instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_deals_damage_with_an_added_types_data() {
    let folder = tempfile::tempdir().unwrap();
    pack(folder.path());
    let dir = scene::add(plugins::packages_of(&[
        "orewyn_test_entities",
        "orewyn_test_hunger",
    ]));
    let config = world("survival", 0.5, Some(folder.path()));
    let instance = start_plugins(&scene::add(dir.clone()), &config).await;
    let mut d = duel_on(instance, 63.0).await;
    scene::difficulty(&d.instance, "hard");
    equip(&mut d, "Bob", CHEST, "diamond_chestplate", WARD, 0).await;
    fought(&mut d.bob).await;
    d.instance.command("any zap Bob");
    let got = fought(&mut d.bob).await;
    // Half as much again on hard, and the chestplate takes nothing off.
    assert_health(&got, 14.0);
    let fed = |f: &Fought| matches!(f, Fought::Food { saturation, .. } if *saturation == 0.0);
    assert!(got.iter().any(fed), "no exhaustion: {got:?}");
    // Longer than the invulnerability after a hit.
    clock::sleep(Duration::from_secs(1)).await;
    d.instance.command("any zap-dead Bob");
    let got = fought(&mut d.bob).await;
    let died = Fought::Died("death.attack.zap(Bob)".to_owned());
    assert!(got.contains(&died), "{got:?}");
    d.instance.shutdown().await;
}
