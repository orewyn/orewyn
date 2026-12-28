//! The registry entries that a data pack adds, as a client meets them.

use std::path::Path;

use crate::common;

use common::building::{start, world};
use common::folders::pack_meta;
use common::inventory::{Player, some};
use common::logs;
use orewyn::instance::Instance;
use orewyn::tools::testclient::{Configured, TestClient};

use crate::pack_content::{put, tag};

const BIOME: &str = r##"{"has_precipitation": true, "temperature": 0.5, "downfall": 0.5,
    "effects": {"water_color": "#3f76e4"}, "attributes": {"minecraft:visual/sky_color": "#102030"}}"##;

fn enchantment() -> String {
    r##"{"description": {"translate": "enchantment.t.zap"}, "supported_items": "#minecraft:swords",
        "weight": 1, "max_level": 3, "anvil_cost": 1, "slots": ["mainhand"],
        "min_cost": {"base": 1, "per_level_above_first": 1},
        "max_cost": {"base": 9, "per_level_above_first": 1},
        "effects": {"minecraft:damage": [{"effect": {"type": "minecraft:add", "value": 2.0}}]}}"##
        .to_owned()
}

/// One entry of each registry that can be added to, with the file and a key of its data.
fn entries() -> Vec<(&'static str, String, &'static str)> {
    let text = r#""description": {"translate": "t.a"}"#;
    let sound = r#""sound_event": "minecraft:music_disc.11""#;
    let entry = |registry, json: String, key| (registry, json, key);
    vec![
        entry(
            "banner_pattern",
            r#"{"asset_id": "t:a", "translation_key": "t.a"}"#.into(),
            "asset_id",
        ),
        entry(
            "damage_type",
            r#"{"message_id": "a", "scaling": "always", "exhaustion": 0.1}"#.into(),
            "scaling",
        ),
        entry("enchantment", enchantment(), "max_level"),
        entry(
            "instrument",
            format!(r#"{{{sound}, "use_duration": 1.0, "range": 9.0, {text}}}"#),
            "range",
        ),
        entry(
            "jukebox_song",
            format!(r#"{{{sound}, "length_in_seconds": 3.0, "comparator_output": 1, {text}}}"#),
            "comparator_output",
        ),
        entry(
            "painting_variant",
            r#"{"width": 2, "height": 1, "asset_id": "t:a"}"#.into(),
            "width",
        ),
        entry(
            "trim_material",
            format!(r#"{{"palette_id": "t:a", {text}}}"#),
            "palette_id",
        ),
        entry(
            "trim_pattern",
            format!(r#"{{"asset_id": "t:a", {text}}}"#),
            "asset_id",
        ),
        entry("worldgen/biome", BIOME.into(), "effects"),
    ]
}

fn pack(folder: &Path) {
    pack_meta(folder, "p");
    for (registry, json, _) in entries() {
        put(folder, &format!("t/{registry}/zz.json"), &json);
    }
    // Sorted before the others, although read after them.
    put(folder, "a/banner_pattern/z.json", &entries()[0].1);
    put(folder, "t/enchantment/broken.json", "{}");
    put(
        folder,
        "minecraft/enchantment/sharpness.json",
        &enchantment(),
    );
    put(folder, "t/wolf_variant/a.json", "{}");
    let zap = r#"{"values": ["t:zz", "t:broken"]}"#;
    put(
        folder,
        "t/tags/enchantment/zaps.json",
        r#"{"values": ["t:zz"]}"#,
    );
    put(
        folder,
        "minecraft/tags/enchantment/in_enchanting_table.json",
        zap,
    );
}

async fn join(instance: &Instance) -> (Player, Configured) {
    let mut client = TestClient::connect(instance.local_addr()).await.unwrap();
    client.login("Ann", |_, _| {}).await.unwrap();
    let configured = client.configure(None).await.unwrap();
    client.join().await.unwrap();
    let mut player = Player::new(client);
    player.wait(1_500).await;
    (player, configured)
}

fn ids<'a>(seen: &'a Configured, registry: &str) -> Vec<&'a str> {
    let name = format!("minecraft:{registry}");
    let (_, entries) = seen.entries.iter().find(|(r, _)| *r == name).unwrap();
    entries.iter().map(|(id, _)| id.as_str()).collect()
}

#[tokio::test]
async fn a_client_gets_the_entries_of_a_pack_after_vanillas() {
    logs::capture();
    let folder = tempfile::tempdir().unwrap();
    pack(folder.path());
    let plain = start(&world("survival", 0.5, None), "stone").await;
    let (_, vanilla) = join(&plain).await;
    plain.shutdown().await;
    let instance = start(&world("survival", 0.5, Some(folder.path())), "stone").await;
    let (_, seen) = join(&instance).await;

    for (registry, _, key) in entries() {
        let name = format!("minecraft:{registry}");
        let (_, sent) = seen.entries.iter().find(|(r, _)| *r == name).unwrap();
        let before = ids(&vanilla, registry);
        let (old, new) = sent.split_at(before.len());
        assert_eq!(
            old.iter().map(|(id, _)| id.as_str()).collect::<Vec<_>>(),
            before
        );
        assert!(old.iter().all(|(_, data)| data.is_none()), "{registry}");
        let expected: &[&str] = if registry == "banner_pattern" {
            &["a:z", "t:zz"]
        } else {
            &["t:zz"]
        };
        assert_eq!(
            new.iter().map(|(id, _)| id.as_str()).collect::<Vec<_>>(),
            expected,
            "{registry}: {:#?}",
            logs::lines()
        );
        let data = format!("{:?}", new[0].1);
        assert!(data.contains(key), "{registry}: {data}");
    }
    let added = i32::try_from(ids(&vanilla, "enchantment").len()).unwrap();
    assert_eq!(tag(&seen, "minecraft:enchantment", "t:zaps"), [added]);
    let table = tag(
        &seen,
        "minecraft:enchantment",
        "minecraft:in_enchanting_table",
    );
    assert!(table.contains(&added) && table.len() > 1);
    let left_out = "an entry of a data pack is left out";
    for name in [
        "enchantment/t:broken",
        "enchantment/minecraft:sharpness",
        "wolf_variant/t:a",
    ] {
        assert!(
            logs::has_line(&[left_out, name]),
            "{name}: {:#?}",
            logs::lines()
        );
    }
    instance.shutdown().await;
}

/// The stack in the first slot of the bar, with its components as text.
fn held(player: &Player) -> String {
    let found = crate::give_components::components(player, 36);
    assert_eq!(player.own.at(36), some("diamond_sword", 1), "{found}");
    found
}

#[tokio::test]
async fn an_added_enchantment_and_biome_are_saved_by_name() {
    logs::capture();
    let folder = tempfile::tempdir().unwrap();
    pack(folder.path());
    let base = world("survival", 0.5, Some(folder.path()));
    let grove = base.replace(
        "generator = \"test:flat\"",
        "generator = \"orewyn:flat\"\nbiome = \"t:zz\"",
    );

    let instance = start(&grove, "stone").await;
    let (mut ann, seen) = join(&instance).await;
    let enchantment = ids(&seen, "enchantment").len() - 1;
    instance.command("give Ann diamond_sword[enchantments={\"t:zz\":2}]");
    ann.until(|a| a.own.at(36) == some("diamond_sword", 1))
        .await;
    let given = held(&ann);
    assert!(given.contains(&format!("VarInt({enchantment})")), "{given}");
    drop(ann);
    instance.shutdown().await;

    // Without the pack, the chunks of the added biome do not load, and nothing writes over
    // them. The item keeps the enchantment, which the client is not shown.
    let pack_folder = folder.path().join("datapacks");
    let away = folder.path().join("away");
    std::fs::rename(&pack_folder, &away).unwrap();
    let instance = start(&base, "stone").await;
    let (ann, _) = join(&instance).await;
    let without = held(&ann);
    assert!(!without.contains("Enchantments"), "{without}");
    assert!(logs::has_line(&["unknown biome t:zz"]), "{:#?}", logs::lines());
    drop(ann);
    instance.shutdown().await;

    std::fs::rename(&away, &pack_folder).unwrap();
    let instance = start(&grove, "stone").await;
    let (ann, _) = join(&instance).await;
    let back = held(&ann);
    assert!(back.contains(&format!("VarInt({enchantment})")), "{back}");
    instance.shutdown().await;
}
