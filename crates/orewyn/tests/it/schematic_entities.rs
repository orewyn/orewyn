//! Entities in schematics: a plugin exports a box that holds them, and another instance
//! places what it wrote (issue 660).

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use std::fmt::Write as _;
use std::path::Path;
use std::time::{Duration, Instant};

use crate::common;

use common::building::{HOTBAR, acked, item, joined, place, providers, start, world};
use common::plugins;
use common::worlds::{entity_kind, seen};
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::BlockFace;
use orewyn::tools::testclient::{ShownEntity, TestClient};
use orewyn_shared::schematic::Schematic;

/// Uses one `name` of the creative hotbar on a face of the block at `at`.
async fn put(client: &mut TestClient, name: &str, at: [i32; 3], face: BlockFace, sequence: i32) {
    client.set_creative_slot(HOTBAR, item(name)).await.unwrap();
    client.use_item_on(at, face, sequence).await.unwrap();
    assert_eq!(acked(client, 500).await, Some(sequence), "{name}");
}

/// The entities that the client shows, once it shows `n`, by their kind.
async fn shown(client: &mut TestClient, n: usize) -> Vec<ShownEntity> {
    let deadline = Instant::now() + Duration::from_secs(30);
    while client.entities().count() < n {
        assert!(Instant::now() < deadline, "{:#?}", common::logs::lines());
        seen(client, 100).await;
    }
    seen(client, 500).await;
    let mut all: Vec<ShownEntity> = client.entities().cloned().collect();
    all.sort_by_key(|e| e.kind);
    assert_eq!(all.len(), n, "{all:#?}");
    all
}

fn positions(all: &[ShownEntity]) -> Vec<(i32, (f64, f64, f64))> {
    all.iter().map(|e| (e.kind, e.position)).collect()
}

fn expected(at: &[(&str, (f64, f64, f64))]) -> Vec<(i32, (f64, f64, f64))> {
    let mut all: Vec<_> = at.iter().map(|&(k, p)| (entity_kind(k), p)).collect();
    all.sort_by_key(|&(k, _)| k);
    all
}

/// A world with a wall, an item frame on it, an armour stand and a cow.
async fn build_scene(path: &Path) {
    let instance = start(&world("creative", 0.5, Some(path)), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    for (sequence, x) in (1..).zip(-1..=0) {
        place(&mut ann, "stone", [x, 62, 3], sequence * 2).await;
        place(&mut ann, "stone", [x, 63, 3], sequence * 2 + 1).await;
    }
    assert_eq!(acked(&mut ann, 800).await, Some(5));
    put(&mut ann, "item_frame", [-1, 64, 3], BlockFace::North, 20).await;
    put(&mut ann, "armor_stand", [2, 62, 1], BlockFace::Up, 21).await;
    instance.command("summon cow 0.5 63.0 1.5");
    shown(&mut ann, 3).await;
    drop(ann);
    instance.shutdown().await;
}

/// The schematic that the test plugin exports from the world at `path`.
async fn export(path: &Path, out: &str) -> Vec<u8> {
    let dir = plugins::package_of("orewyn_test_templates")
        .set("test:templates", "worlds = [\"orewyn:lobby\"]")
        .settings(
            "test:templates",
            &format!("export-to = {out:?}, export-box = \"-2 63 1 2 64 3\""),
        );
    let worlds = format!(
        "[worlds]\ndefault = \"orewyn:lobby\"\nview-distance = 2\n[worlds.\"orewyn:lobby\"]\n\
         storage = \"vanilla:anvil\"\npath = '{}'\n",
        path.display()
    );
    let config = plugins::config(&dir, &worlds);
    let instance = Instance::start_full(&config, Vec::new(), None, &providers("stone"))
        .await
        .unwrap();
    let ann = joined(&instance, "Ann").await;
    let file = Path::new(out).join("spawn.schem");
    let deadline = Instant::now() + Duration::from_secs(30);
    while !file.exists() {
        assert!(Instant::now() < deadline, "{:#?}", common::logs::lines());
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    drop(ann);
    instance.shutdown().await;
    std::fs::read(file).unwrap()
}

#[tokio::test]
async fn an_exported_box_keeps_its_entities_and_a_plugin_places_them() {
    common::logs::capture();
    let tmp = tempfile::tempdir().unwrap();
    let source = tmp.path().join("world");
    build_scene(&source).await;
    let out = "target/test-schematic-entities";
    let _ = std::fs::remove_dir_all(out);
    let bytes = export(&source, out).await;
    std::fs::remove_dir_all(out).unwrap();

    let schematic = Schematic::read(&bytes).unwrap();
    let mut ids: Vec<&str> = schematic.entities.iter().map(|e| e.id.as_str()).collect();
    ids.sort_unstable();
    assert_eq!(
        ids,
        [
            "minecraft:armor_stand",
            "minecraft:cow",
            "minecraft:item_frame"
        ]
    );

    let mut hex = String::new();
    for byte in &bytes {
        write!(hex, "{byte:02x}").unwrap();
    }
    let dir = plugins::package_of("orewyn_test_templates")
        .set("test:templates", "worlds = [\"orewyn:world\"]")
        .settings("test:templates", &format!("paste = \"{hex}\""));
    let config = plugins::config(&dir, &world("creative", 0.5, None));
    let instance = Instance::start_full(&config, Vec::new(), None, &providers("stone"))
        .await
        .unwrap();
    let mut ann = joined(&instance, "Ann").await;
    ann.say("paste").await.unwrap();
    // The source box starts at -2 63 1 and lands at 10 63 1.
    assert_eq!(
        positions(&shown(&mut ann, 3).await),
        expected(&[
            ("item_frame", (11.0, 64.0, 2.0)),
            ("armor_stand", (14.5, 63.0, 1.5)),
            ("cow", (12.5, 63.0, 1.5)),
        ])
    );
    instance.shutdown().await;
}
