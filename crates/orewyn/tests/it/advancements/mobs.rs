//! Where a mob was, what it wore and its variant earn advancements (issue #3726).

use std::path::Path;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::{Other, TestClient};
use serde_json::json;

use super::{earned, saved};
use crate::common::building::registry_id;
use crate::common::clock::InGame;
use crate::common::folders::{pack_meta, vanilla_advancements};
use crate::common::worlds::{join, seen};
use crate::common::{plugins, scene};
use crate::mobs_hurt::until;

/// A white banner as a raid captain wears it.
const OMINOUS_BANNER: &str = "{id:\"minecraft:white_banner\",count:1,components:{\
    \"minecraft:item_name\":{translate:\"block.minecraft.ominous_banner\"},\
    \"minecraft:banner_patterns\":[\
    {color:\"cyan\",pattern:\"minecraft:rhombus\"},\
    {color:\"light_gray\",pattern:\"minecraft:stripe_bottom\"},\
    {color:\"gray\",pattern:\"minecraft:stripe_center\"},\
    {color:\"light_gray\",pattern:\"minecraft:border\"},\
    {color:\"black\",pattern:\"minecraft:stripe_middle\"},\
    {color:\"light_gray\",pattern:\"minecraft:half_horizontal\"},\
    {color:\"light_gray\",pattern:\"minecraft:circle\"},\
    {color:\"black\",pattern:\"minecraft:border\"}]}}";

/// Advancements for a zombie that was at least, and at most, some way from its killer.
fn distances(folder: &Path) {
    pack_meta(folder, "test");
    let dir = folder.join("datapacks/test/data/test/advancement");
    std::fs::create_dir_all(&dir).unwrap();
    for (name, horizontal) in [
        ("near", json!({ "min": 1.0 })),
        ("far", json!({ "min": 50.0 })),
    ] {
        let entity = json!({ "type": "minecraft:entity_properties", "entity": "this", "predicate": {
            "minecraft:entity_type": "minecraft:zombie",
            "minecraft:distance": { "horizontal": horizontal },
        }});
        let json = json!({ "criteria": { "done": {
            "trigger": "minecraft:player_killed_entity",
            "conditions": { "entity": entity },
        }}});
        std::fs::write(dir.join(format!("{name}.json")), json.to_string()).unwrap();
    }
}

/// A survival world in `folder` whose mobs `test:herd` runs, which tames at the first try.
async fn herd(folder: &Path) -> (Instance, TestClient) {
    vanilla_advancements(folder);
    let dir = scene::add(plugins::packages_of(&[
        "orewyn_test_flat",
        "orewyn_test_herd",
    ]));
    let world = format!(
        "[worlds.\"orewyn:world\"]\ngame-mode = \"survival\"\ngenerator = \"test:flat\"\n\
         physics = \"vanilla:physics\"\nmobs = \"test:herd\"\nspawn = [0.5, 63.0, 0.5]\n\
         storage = \"vanilla:anvil\"\npath = {:?}\n",
        folder.display()
    );
    let instance = plugins::start(&dir, &world).await;
    let (ann, _) = join(&instance, "Ann").await;
    (instance, ann)
}

/// Summons the mob and strikes it until its death is surely told of.
async fn slay(instance: &Instance, ann: &mut TestClient, kind: &str, at: [f64; 3], data: &str) {
    let wanted = registry_id("entity_type", kind);
    let spawned = |seen: &[Other]| {
        seen.iter().find_map(|o| match o {
            Other::Spawned { id, kind, .. } if *kind == wanted => Some(*id),
            _ => None,
        })
    };
    scene::summon(instance, kind, at, &format!("{{NoAI:1b{data}}}"));
    let mut seen = Vec::new();
    until(ann, &mut seen, |s| spawned(s).is_some()).await;
    let id = spawned(&seen).unwrap();
    // 10 health and 8 damage a blow, each after the cooldown of the sword.
    for _ in 0..3 {
        ann.others_in(Duration::from_millis(900)).await.unwrap();
        ann.attack(id).await.unwrap();
    }
    ann.others_in(Duration::from_millis(500)).await.unwrap();
}

#[tokio::test]
async fn a_kill_tells_where_the_mob_was_how_far_and_what_it_wore() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("world");
    distances(&folder);
    let (instance, mut ann) = herd(&folder).await;
    scene::give(&instance, "Ann", "netherite_sword", 1);
    slay(&instance, &mut ann, "ghast", [3.0, 63.0, 0.5], "").await;
    slay(&instance, &mut ann, "zombie", [2.5, 63.0, 0.5], "").await;
    let banner = format!(",equipment:{{head:{OMINOUS_BANNER}}}");
    slay(&instance, &mut ann, "pillager", [2.5, 63.0, 0.5], &banner).await;
    drop(ann);
    instance.shutdown().await;

    let saved = saved(&folder);
    earned(&saved, "nether/uneasy_alliance", "killed_ghast");
    earned(&saved, "adventure/voluntary_exile", "voluntary_exile");
    assert!(
        saved["test:near"]["criteria"]["done"].is_string(),
        "{saved:#}"
    );
    assert!(saved["test:far"]["criteria"]["done"].is_null(), "{saved:#}");
}

/// Summons the animal beside Ann, who gives it the food that tames it.
async fn tame(instance: &Instance, ann: &mut TestClient, kind: &str, food: &str, variant: &str) {
    scene::give(instance, "Ann", food, 1);
    let data = format!("{{NoAI:1b,variant:\"minecraft:{variant}\"}}");
    scene::summon(instance, kind, [1.5, 63.0, 0.5], &data);
    let wanted = registry_id("entity_type", kind);
    let spawned = |got: &[Other]| {
        got.iter().find_map(|o| match o {
            Other::Spawned { id, kind, .. } if *kind == wanted => Some(*id),
            _ => None,
        })
    };
    let mut got = Vec::new();
    until(ann, &mut got, |s| spawned(s).is_some()).await;
    let animal = spawned(&got).unwrap();
    ann.use_entity(animal, InteractionHand::MainHand)
        .await
        .unwrap();
    seen(ann, 600).await;
}

#[tokio::test]
async fn taming_tells_the_variant_of_a_cat_and_of_a_wolf() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("world");
    let (instance, mut ann) = herd(&folder).await;
    tame(&instance, &mut ann, "cat", "cod", "tabby").await;
    tame(&instance, &mut ann, "wolf", "bone", "ashen").await;
    drop(ann);
    instance.shutdown().await;

    let saved = saved(&folder);
    earned(&saved, "husbandry/complete_catalogue", "minecraft:tabby");
    earned(&saved, "husbandry/whole_pack", "minecraft:ashen");
}
