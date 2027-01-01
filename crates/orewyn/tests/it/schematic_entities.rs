//! Entities in schematics: a plugin exports a box that holds them, and another instance
//! places what it wrote (issue 660).

use crate::common::clock;
use crate::common::clock::count_ticks;
use crate::common::scene;
use std::fmt::Write as _;
use std::path::Path;
use std::time::Duration;

use crate::common;

use crate::placed_entities::put;
use crate::placed_entities::shown;
use common::building::{ack_of, joined, place, providers, world};
use common::plugins;
use common::worlds::{entity_kind, seen};
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::BlockFace;
use orewyn::tools::testclient::{ShownEntity, TestClient};
use orewyn_shared::schematic::{Entity, Schematic};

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
    let instance = scene::start(&world("creative", 0.5, Some(path)), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    for (sequence, x) in (1..).zip(-1..=0) {
        place(&mut ann, "stone", [x, 62, 3], sequence * 2).await;
        place(&mut ann, "stone", [x, 63, 3], sequence * 2 + 1).await;
    }
    assert_eq!(ack_of(&mut ann, 5).await, Some(5));
    put(&mut ann, "item_frame", [-1, 64, 3], BlockFace::North, 20).await;
    put(&mut ann, "armor_stand", [2, 62, 1], BlockFace::Up, 21).await;
    scene::summon(&instance, "cow", [0.5, 63.0, 1.5], "");
    shown(&mut ann, 3).await;
    drop(ann);
    instance.shutdown().await;
}

/// The schematic that the test plugin exports from the world at `path`, into the folder `out`
/// that is removed again.
async fn export(path: &Path, out: &str) -> Vec<u8> {
    let _ = std::fs::remove_dir_all(out);
    let dir = plugins::package_of("orewyn_test_templates").settings(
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
        .inspect(count_ticks)
        .unwrap();
    let ann = joined(&instance, "Ann").await;
    let file = Path::new(out).join("spawn.schem");
    let deadline = clock::now() + Duration::from_secs(30);
    while !file.exists() {
        assert!(clock::now() < deadline, "{:#?}", common::logs::lines());
        clock::sleep(Duration::from_millis(50)).await;
    }
    drop(ann);
    instance.shutdown().await;
    let bytes = std::fs::read(file).unwrap();
    std::fs::remove_dir_all(out).unwrap();
    bytes
}

/// The test plugin that pastes the schematic `bytes` when a player says `paste`.
pub(crate) fn paster(bytes: &[u8]) -> plugins::Dir {
    pasting(plugins::package_of("orewyn_test_templates"), bytes)
}

/// [`paster`] in a folder that already holds `test:templates`.
pub(crate) fn pasting(dir: plugins::Dir, bytes: &[u8]) -> plugins::Dir {
    let mut hex = String::new();
    for byte in bytes {
        write!(hex, "{byte:02x}").unwrap();
    }
    dir.settings("test:templates", &format!("paste = \"{hex}\""))
}

#[tokio::test]
async fn an_exported_box_keeps_its_entities_and_a_plugin_places_them() {
    common::logs::capture();
    let tmp = tempfile::tempdir().unwrap();
    let source = tmp.path().join("world");
    build_scene(&source).await;
    let bytes = export(&source, "exports/test-schematic-entities").await;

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

    let dir = paster(&bytes);
    let config = plugins::config(&dir, &world("creative", 0.5, None));
    let instance = Instance::start_full(&config, Vec::new(), None, &providers("stone"))
        .await
        .inspect(count_ticks)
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

/// Waits until the client shows `n` entities, and returns their kinds.
pub(crate) async fn left(client: &mut TestClient, n: usize) -> Vec<i32> {
    let deadline = clock::now() + Duration::from_secs(30);
    while client.entities().count() != n {
        assert!(clock::now() < deadline, "{:#?}", common::logs::lines());
        seen(client, 100).await;
    }
    shown(client, n).await.iter().map(|e| e.kind).collect()
}

/// An entity of a schematic with no data of its own.
fn bare(id: &str, pos: [f64; 3]) -> Entity {
    Entity {
        pos: pos.into(),
        id: id.to_owned(),
        // An empty network NBT compound.
        data: vec![10, 0],
    }
}

#[tokio::test]
async fn a_plugin_removes_the_entities_that_it_placed_with_a_tag_and_no_others() {
    common::logs::capture();
    let tmp = tempfile::tempdir().unwrap();
    let source = tmp.path().join("world");
    build_scene(&source).await;
    let bytes = export(&source, "exports/test-schematic-undo").await;
    let mut schematic = Schematic::read(&bytes).unwrap();
    // Carts and boats are kept apart from the mobs and from the placed entities.
    let cart = bare("minecraft:chest_minecart", [3.5, 0.0, 0.5]);
    let boat = bare("minecraft:oak_boat", [0.5, 0.0, 0.5]);
    schematic.entities.extend([cart, boat]);
    let saved = tmp.path().join("pasted");
    let dir = paster(&schematic.write().unwrap());
    let config = plugins::config(&dir, &world("creative", 0.5, Some(&saved)));
    let stone = providers("stone");
    let start = || Instance::start_full(&config, Vec::new(), None, &stone);

    let instance = start().await.inspect(count_ticks).unwrap();
    let mut ann = joined(&instance, "Ann").await;
    ann.say("paste").await.unwrap();
    let before = left(&mut ann, 5).await;
    ann.say("paste tagged").await.unwrap();
    shown(&mut ann, 10).await;
    drop(ann);
    instance.shutdown().await;

    // The note is saved with each entity.
    let instance = start().await.unwrap();
    let mut ann = joined(&instance, "Ann").await;
    shown(&mut ann, 10).await;
    ann.say("undo").await.unwrap();
    assert_eq!(left(&mut ann, 5).await, before);
    instance.shutdown().await;
}
