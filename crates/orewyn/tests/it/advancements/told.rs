//! A plugin tells of raids, cures, bee nests, catalysts and crafters (issue #3745).

use std::path::Path;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Other, TestClient};
use serde_json::{Value, json};

use super::{earned, saved};
use crate::common::building::registry_id;
use crate::common::clock::InGame;
use crate::common::folders::{pack_meta, vanilla_advancements};
use crate::common::worlds::{join, seen};
use crate::common::{plugins, scene};
use crate::mobs_hurt::until;

fn entity(kind: &str) -> Value {
    json!({ "type": "minecraft:entity_properties", "entity": "this",
        "predicate": { "minecraft:entity_type": format!("minecraft:{kind}") } })
}

/// Advancements with conditions on what the vanilla ones do not look at.
fn pack(folder: &Path) {
    pack_meta(folder, "test");
    let dir = folder.join("datapacks/test/data/test/advancement");
    std::fs::create_dir_all(&dir).unwrap();
    let cured = |zombie, villager| {
        json!({ "trigger": "minecraft:cured_zombie_villager",
            "conditions": { "zombie": entity(zombie), "villager": entity(villager) } })
    };
    let bloomed = |mob, blow| {
        json!({ "trigger": "minecraft:kill_mob_near_sculk_catalyst",
            "conditions": { "entity": entity(mob),
                "killing_blow": { "direct_entity": { "minecraft:entity_type": blow } } } })
    };
    for (name, criterion) in [
        ("exile", json!({ "trigger": "minecraft:voluntary_exile" })),
        ("cured", cured("zombie_villager", "villager")),
        ("swapped", cured("villager", "zombie_villager")),
        ("bloomed", bloomed("zombie", "minecraft:player")),
        ("shot", bloomed("zombie", "minecraft:arrow")),
    ] {
        let json = json!({ "criteria": { "done": criterion } });
        std::fs::write(dir.join(format!("{name}.json")), json.to_string()).unwrap();
    }
}

async fn spawned(ann: &mut TestClient, kind: &str) -> i32 {
    let wanted = registry_id("entity_type", kind);
    let find = |got: &[Other]| {
        got.iter().find_map(|o| match o {
            Other::Spawned { id, kind, .. } if *kind == wanted => Some(*id),
            _ => None,
        })
    };
    let mut got = Vec::new();
    until(ann, &mut got, |s| find(s).is_some()).await;
    find(&got).unwrap()
}

async fn summon(instance: &Instance, ann: &mut TestClient, kind: &str, x: f64) -> i32 {
    scene::summon(instance, kind, [x, 63.0, 0.5], "{NoAI:1b}");
    spawned(ann, kind).await
}

#[tokio::test]
async fn what_a_plugin_tells_of_earns_advancements() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("world");
    vanilla_advancements(&folder);
    pack(&folder);
    let plugins_dir = scene::add(plugins::packages_of(&[
        "orewyn_test_flat",
        "orewyn_test_herd",
        "orewyn_test_raids",
    ]));
    let world = format!(
        "[worlds.\"orewyn:world\"]\ngame-mode = \"survival\"\ngenerator = \"test:flat\"\n\
         physics = \"vanilla:physics\"\nmobs = \"test:herd\"\nspawn = [0.5, 63.0, 0.5]\n\
         storage = \"vanilla:anvil\"\npath = {folder:?}\n"
    );
    let instance = plugins::start(&plugins_dir, &world).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    // The one tool: it kills the zombie, and its silk touch is what the nest asks for.
    let sword = "netherite_sword[enchantments={\"minecraft:silk_touch\":1}]";
    scene::give(&instance, "Ann", sword, 1);

    let zombie = summon(&instance, &mut ann, "zombie", 2.5).await;
    // 10 health and 8 damage a blow, each after the cooldown of the sword.
    for _ in 0..3 {
        ann.others_in(Duration::from_millis(900)).await.unwrap();
        ann.attack(zombie).await.unwrap();
    }
    summon(&instance, &mut ann, "zombie_villager", 3.5).await;
    summon(&instance, &mut ann, "villager", 4.5).await;
    for slot in 1..=5 {
        ann.select_slot(slot).await.unwrap();
        seen(&mut ann, 300).await;
    }
    drop(ann);
    instance.shutdown().await;

    let saved = saved(&folder);
    earned(
        &saved,
        "adventure/hero_of_the_village",
        "hero_of_the_village",
    );
    earned(&saved, "story/cure_zombie_villager", "cured_zombie");
    earned(&saved, "husbandry/silk_touch_nest", "silk_touch_nest");
    earned(
        &saved,
        "adventure/kill_mob_near_sculk_catalyst",
        "kill_mob_near_sculk_catalyst",
    );
    earned(
        &saved,
        "adventure/crafters_crafting_crafters",
        "crafter_crafted_crafter",
    );
    for name in ["exile", "cured", "bloomed"] {
        let done = &saved[format!("test:{name}")]["criteria"]["done"];
        assert!(done.is_string(), "{name}: {saved:#}");
    }
    for name in ["swapped", "shot"] {
        let done = &saved[format!("test:{name}")]["criteria"]["done"];
        assert!(done.is_null(), "{name}: {saved:#}");
    }
}
