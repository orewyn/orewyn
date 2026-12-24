//! Players place armour stands, item frames, glow item frames and paintings from items: they are
//! shown, survive a restart in Anvil entity files, and are in the copies of a template.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use std::time::{Duration, Instant};

use crate::common;

use common::building::{HOTBAR, acked, item, joined, place, start, world};
use common::inventory::{Player, some};
use common::plugins;
use common::templates::{ANVIL, Format, SLIME};
use common::worlds::{join, seen};
use orewyn::instance::{Instance, WorldProviders};
use orewyn::tools::testclient::protocol::generated::types::{BlockFace, EntityDataValue};
use orewyn::tools::testclient::{ShownEntity, TestClient};

/// The ID of an entity type in the registry of the data generator.
fn kind(name: &str) -> i32 {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../data/vanilla/26.4.1/reports/registries.json"
    );
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let entries = &report["minecraft:entity_type"]["entries"];
    let id = &entries[format!("minecraft:{name}")]["protocol_id"];
    i32::try_from(id.as_i64().unwrap()).unwrap()
}

/// Uses one `name` of the creative hotbar on a face of the block at `at`.
async fn put(client: &mut TestClient, name: &str, at: [i32; 3], face: BlockFace, sequence: i32) {
    client.set_creative_slot(HOTBAR, item(name)).await.unwrap();
    client.use_item_on(at, face, sequence).await.unwrap();
    assert_eq!(acked(client, 500).await, Some(sequence), "{name}");
}

/// Reads until the client shows `n` entities, and then for a while, so that one too many shows.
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

fn of<'a>(all: &'a [ShownEntity], name: &str) -> &'a ShownEntity {
    let wanted = kind(name);
    all.iter()
        .find(|e| e.kind == wanted)
        .unwrap_or_else(|| panic!("no {name}: {all:#?}"))
}

/// A wall of stone along x at z = 3, two blocks high.
async fn build_wall(client: &mut TestClient) {
    let mut sequence = 0;
    for x in -1..=2 {
        for y in [62, 63] {
            sequence += 1;
            place(client, "stone", [x, y, 3], sequence).await;
        }
    }
    assert_eq!(acked(client, 800).await, Some(sequence));
}

fn assert_placed(all: &[ShownEntity]) {
    let stand = of(all, "armor_stand");
    assert_eq!(stand.position, (2.5, 63.0, 1.5));
    // The player looks south; the stand looks back at the player.
    assert_eq!((stand.data, stand.yaw), (0, 180.0));

    let north = EntityDataValue::Direction {
        value: BlockFace::North,
    };
    let frame = of(all, "item_frame");
    assert_eq!(frame.position, (-1.0, 64.0, 2.0));
    assert_eq!(frame.data, 2);
    assert_eq!(frame.metadata.get(&8), Some(&north), "{frame:?}");

    let glow = of(all, "glow_item_frame");
    assert_eq!(glow.position, (-2.0, 63.0, 1.0));
    assert_eq!(glow.data, 1);
    let up = EntityDataValue::Direction {
        value: BlockFace::Up,
    };
    assert_eq!(glow.metadata.get(&8), Some(&up), "{glow:?}");

    let painting = of(all, "painting");
    assert_eq!(painting.position, (1.0, 63.0, 2.0));
    assert_eq!(painting.data, 2);
    assert_eq!(painting.metadata.get(&8), Some(&north), "{painting:?}");
    let variant = painting.metadata.get(&9);
    assert!(
        matches!(variant, Some(EntityDataValue::PaintingVariant { .. })),
        "{painting:?}"
    );
}

/// Places one of each on and before a new wall.
async fn place_each(client: &mut TestClient) {
    build_wall(client).await;
    let (up, north) = (BlockFace::Up, BlockFace::North);
    put(client, "armor_stand", [2, 62, 1], up, 20).await;
    put(client, "item_frame", [-1, 64, 3], north, 21).await;
    put(client, "glow_item_frame", [-2, 62, 1], up, 22).await;
    put(client, "painting", [1, 63, 3], north, 23).await;
}

#[tokio::test]
async fn placed_entities_are_shown_and_survive_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let config = world("creative", 0.5, Some(&dir.path().join("world")));
    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    place_each(&mut ann).await;
    let (up, north) = (BlockFace::Up, BlockFace::North);
    // No painting lies on a floor, and no second frame hangs where one is.
    put(&mut ann, "painting", [0, 62, 1], up, 24).await;
    put(&mut ann, "item_frame", [-1, 64, 3], north, 25).await;
    // Nor a frame where the painting reaches beyond the block that it is sent at.
    put(&mut ann, "item_frame", [0, 63, 3], north, 26).await;
    let before = shown(&mut ann, 4).await;
    assert_placed(&before);
    drop(ann);
    instance.shutdown().await;

    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let after = shown(&mut ann, 4).await;
    assert_eq!(after, before);
    instance.shutdown().await;
}

/// The template is a world that players built in; the plugin moves each player who joins to a
/// copy of its own.
async fn copies_hold_the_entities(format: Format) {
    let tmp = tempfile::tempdir().unwrap();
    let template = tmp.path().join(format.name);
    let built = world("creative", 0.5, Some(&template)).replace(ANVIL.storage, format.storage);
    let instance = start(&built, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    place_each(&mut ann).await;
    shown(&mut ann, 4).await;
    drop(ann);
    instance.shutdown().await;

    let dir = plugins::package_of("orewyn_test_templates")
        .set("test:templates", "worlds = [\"orewyn:lobby\", \"test:*\"]");
    let config = plugins::config(
        &dir,
        &format!(
            "[worlds]\nview-distance = 2\n[worlds.\"orewyn:lobby\"]\n\
             [templates.\"test:arena\"]\nstorage = \"{}\"\npath = '{}'\n",
            format.storage,
            template.display()
        ),
    );
    let providers = WorldProviders::default();
    let instance = Instance::start_full(&config, Vec::new(), None, &providers)
        .await
        .unwrap();
    for name in ["Ann", "Bob"] {
        let (mut client, _) = join(&instance, name).await;
        assert_placed(&shown(&mut client, 4).await);
    }
    instance.shutdown().await;
}

#[tokio::test]
async fn copies_of_an_anvil_template_hold_its_placed_entities() {
    Box::pin(copies_hold_the_entities(ANVIL)).await;
}

#[tokio::test]
async fn copies_of_a_slime_template_hold_its_placed_entities() {
    Box::pin(copies_hold_the_entities(SLIME)).await;
}

#[tokio::test]
async fn in_survival_a_placed_frame_takes_one_item() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    instance.command("give Ann item_frame 2");
    ann.until(|p| p.own.at(36) == some("item_frame", 2)).await;
    ann.use_on([1, 62, 2]).await;
    ann.until(|p| p.own.at(36) == some("item_frame", 1)).await;
    let all = shown(&mut ann.client, 1).await;
    assert_eq!(of(&all, "item_frame").position, (1.0, 63.0, 2.0));
    instance.shutdown().await;
}
