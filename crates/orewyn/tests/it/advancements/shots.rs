//! Hitting a target and the kills and hurts of arrows earn advancements (issue #1341).

use std::path::Path;

use orewyn::instance::Instance;
use orewyn::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::TestClient;
use serde_json::{Value, json};

use crate::bows::shoot;
use crate::common::building::{joined, mob_world, start, world};
use crate::common::folders::{pack_meta, vanilla_advancements};
use crate::common::worlds::seen;

/// Towards positive x.
const EAST: f32 = -90.0;

/// A data pack of the world `folder` with one advancement for each name and criterion.
pub(super) fn pack(folder: &Path, advancements: &[(&str, &str, Value)]) {
    pack_meta(folder, "test");
    let dir = folder.join("datapacks/test/data/test/advancement");
    std::fs::create_dir_all(&dir).unwrap();
    for (name, trigger, conditions) in advancements {
        let trigger = format!("minecraft:{trigger}");
        let json =
            json!({ "criteria": { "done": { "trigger": trigger, "conditions": conditions } } });
        std::fs::write(dir.join(format!("{name}.json")), json.to_string()).unwrap();
    }
}

/// Whether the one player who has `test:{name}` in `folder` did it.
pub(super) fn has_of_pack(folder: &Path, name: &str) -> bool {
    let files = std::fs::read_dir(folder.join("players/advancements")).unwrap();
    files
        .map(|file| std::fs::read_to_string(file.unwrap().path()).unwrap())
        .map(|text| serde_json::from_str::<Value>(&text).unwrap())
        .any(|saved| saved[format!("test:{name}")]["criteria"]["done"].is_string())
}

/// Ann with a bow and arrows, and Bob six blocks to the east.
async fn archers(folder: &Path) -> (Instance, TestClient, TestClient) {
    let instance = start(&world("survival", 0.5, Some(folder)), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    bob.move_to(6.5, 63.0, 0.5).await.unwrap();
    instance.command("give Ann bow");
    instance.command("give Ann arrow 4");
    seen(&mut ann, 600).await;
    seen(&mut bob, 300).await;
    (instance, ann, bob)
}

#[tokio::test]
async fn the_hurts_and_kills_of_arrows_tell_the_type_of_the_damage() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("world");
    vanilla_advancements(&folder);
    let projectile = json!([{ "id": "minecraft:is_projectile", "expected": true }]);
    let player = json!({
        "type": "minecraft:entity_properties",
        "entity": "this",
        "predicate": { "minecraft:entity_type": "minecraft:player" },
    });
    pack(
        &folder,
        &[
            (
                "hurt",
                "entity_hurt_player",
                json!({ "damage": { "type": { "tags": projectile } } }),
            ),
            (
                "shot_dead",
                "player_killed_entity",
                json!({ "killing_blow": { "tags": projectile } }),
            ),
            (
                "arrow_kill",
                "killed_by_arrow",
                json!({ "fired_from_weapon": { "items": "minecraft:bow" }, "victims": [player] }),
            ),
        ],
    );
    let (instance, mut ann, mut bob) = archers(&folder).await;
    // A full draw takes at least 6 of Bob's 20, so the fourth arrow kills at the latest.
    for _ in 0..4 {
        shoot(&mut ann, (EAST, -2.0), 1300).await;
        seen(&mut bob, 1_000).await;
    }
    drop((ann, bob));
    instance.shutdown().await;

    let files = std::fs::read_dir(folder.join("players/advancements")).unwrap();
    let took_aim = files
        .map(|file| std::fs::read_to_string(file.unwrap().path()).unwrap())
        .any(|text| text.contains("minecraft:adventure/shoot_arrow"));
    assert!(took_aim, "no Take Aim");
    for name in ["hurt", "shot_dead", "arrow_kill"] {
        assert!(has_of_pack(&folder, name), "{name}");
    }
}

#[tokio::test]
async fn an_arrow_that_kills_a_mob_is_told_of() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("world");
    let cow = json!({
        "type": "minecraft:entity_properties",
        "entity": "this",
        "predicate": { "minecraft:entity_type": "minecraft:cow" },
    });
    pack(
        &folder,
        &[(
            "cow",
            "killed_by_arrow",
            json!({ "victims": [cow], "unique_entity_types": 1 }),
        )],
    );
    let instance = start(
        &format!(
            "{}storage = \"vanilla:anvil\"\npath = {:?}\n",
            mob_world("survival"),
            folder.display()
        ),
        "stone",
    )
    .await;
    let mut ann = joined(&instance, "Ann").await;
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    instance.command("give Ann bow");
    instance.command("give Ann arrow 3");
    // `NoAI` keeps the cow in the line of fire: it neither strolls nor runs from a hit.
    instance.command("summon cow 3.5 63 0.5 {NoAI:1b}");
    // A full draw takes at least 6 of its 10 health, so the second arrow kills.
    for _ in 0..3 {
        seen(&mut ann, 600).await;
        shoot(&mut ann, (EAST, 17.0), 1300).await;
        seen(&mut ann, 600).await;
    }
    drop(ann);
    instance.shutdown().await;

    assert!(has_of_pack(&folder, "cow"));
}

#[tokio::test]
async fn a_snowball_on_a_target_is_told_with_its_signal_and_its_way() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("world");
    let far = json!({
        "type": "minecraft:entity_properties",
        "entity": "this",
        "predicate": {
            "minecraft:entity_type": "minecraft:snowball",
            "minecraft:distance": { "horizontal": { "min": 4.0 } },
        },
    });
    pack(
        &folder,
        &[(
            "target",
            "target_hit",
            json!({ "signal_strength": { "min": 1 }, "projectile": [far] }),
        )],
    );
    let instance = start(&world("survival", 0.5, Some(&folder)), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    for y in 63..66 {
        instance.command(&format!("setblock 6 {y} 0 target"));
    }
    instance.command("give Ann snowball");
    seen(&mut ann, 600).await;
    ann.use_item(InteractionHand::MainHand, (EAST, 0.0), 1)
        .await
        .unwrap();
    seen(&mut ann, 1_000).await;
    drop(ann);
    instance.shutdown().await;

    assert!(has_of_pack(&folder, "target"));
}

#[tokio::test]
async fn a_piercing_arrow_is_told_with_all_that_it_killed() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("world");
    let chicken = json!({
        "type": "minecraft:entity_properties",
        "entity": "this",
        "predicate": { "minecraft:entity_type": "minecraft:chicken" },
    });
    pack(
        &folder,
        &[(
            "two",
            "killed_by_arrow",
            json!({
                "fired_from_weapon": { "items": "minecraft:crossbow" },
                "victims": [chicken, chicken],
            }),
        )],
    );
    let text = format!(
        "{}storage = \"vanilla:anvil\"\npath = {:?}\n",
        mob_world("survival"),
        folder.display()
    );
    let instance = start(&text, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    for x in 2..5 {
        instance.command(&format!("setblock {x} 63 0 stone"));
    }
    instance.command("give Ann crossbow[enchantments={\"minecraft:piercing\":1}]");
    instance.command("give Ann arrow");
    seen(&mut ann, 600).await;
    // Draws it, which loads it, and then shoots.
    shoot(&mut ann, (EAST, 0.0), 1600).await;
    seen(&mut ann, 300).await;
    instance.command("summon chicken 2.5 64 0.5");
    instance.command("summon chicken 3.8 64 0.5");
    seen(&mut ann, 100).await;
    ann.use_item(InteractionHand::MainHand, (EAST, 0.0), 2)
        .await
        .unwrap();
    seen(&mut ann, 1_000).await;
    drop(ann);
    instance.shutdown().await;

    assert!(has_of_pack(&folder, "two"));
}
