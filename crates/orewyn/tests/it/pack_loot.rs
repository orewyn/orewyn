//! The loot tables, predicates and item modifiers of a data pack, as a player and a plugin
//! meet them.

use crate::common::scene;
use std::path::Path;
use std::sync::Arc;

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Dropped, Seen, TestClient};
use orewyn::vanilla::loot::Book;
use orewyn_datapack::{Content, Lists, Packs};
use orewyn_shared::world::loot::LootBook;
use serde_json::{Value, json};

use crate::common;
use crate::pack_content::put;
use common::answers::{seen_until, up_to_now};
use common::building::{item, joined, start_plugins, world};
use common::folders::pack_meta;
use common::inventory::Player;
use common::logs;
use common::plugins;
use common::templates::expect;
use common::worlds::nothing_for;

/// A table of one pool with one `entry`.
fn table(entry: &Value) -> String {
    json!({ "pools": [{ "rolls": 1, "entries": [entry] }] }).to_string()
}

fn one(name: &str) -> String {
    table(&json!({ "type": "item", "name": name }))
}

/// Replaces the loot of dirt and of the shipwreck's map chest, which names a new table with a named
/// predicate and item modifier, and has files that are wrong.
fn pack(folder: &Path) {
    pack_meta(folder, "p");
    put(
        folder,
        "minecraft/loot_table/blocks/dirt.json",
        &one("diamond"),
    );
    let gift = json!({ "type": "loot_table", "value": "t:gift" });
    put(
        folder,
        "minecraft/loot_table/chests/shipwreck_map.json",
        &table(&gift),
    );
    let sticks = json!({ "pools": [
        { "rolls": 1, "condition": "t:always", "modifier": "t:three",
          "entries": [{ "type": "item", "name": "stick" }] },
        { "rolls": 1, "condition": "t:torn",
          "entries": [{ "type": "item", "name": "diamond" }] },
        { "rolls": 1, "modifier": "t:torn",
          "entries": [{ "type": "loot_table", "value": "t:torn" }] },
    ] });
    put(folder, "t/loot_table/gift.json", &sticks.to_string());
    let always = r#"{"type": "minecraft:all_of", "terms": []}"#;
    put(folder, "t/predicate/always.json", always);
    let three = r#"{"type": "minecraft:set_count", "count": 3}"#;
    put(folder, "t/item_modifier/three.json", three);
    put(folder, "t/predicate/torn.json", "{");
    put(folder, "t/item_modifier/torn.json", "{");
    put(folder, "t/loot_table/torn.json", "{");
    put(folder, "minecraft/loot_table/blocks/sand.json", "{");
    let timed = r#"{"type": "minecraft:time_check", "value": 1}"#;
    put(folder, "t/predicate/timed.json", timed);
    let lore = json!({ "type": "item", "name": "stick",
        "modifier": { "type": "minecraft:set_lore" } });
    put(folder, "t/loot_table/lore.json", &table(&lore));
}

/// Puts `block` on the floor and breaks it with its drops.
async fn destroy(instance: &Instance, watcher: &mut TestClient, block: &str) {
    scene::block(instance, [2, 63, 0], block);
    expect(watcher, [2, 63, 0], &format!("minecraft:{block}")).await;
    instance.command("setblock 2 63 0 air destroy");
}

fn dropped(s: &Seen) -> Option<i32> {
    match s {
        Seen::Dropped(Dropped::Item(_, stack)) => Some(stack.item),
        _ => None,
    }
}

/// The items that drop when `block` is broken, which drops something.
async fn broken(instance: &Instance, watcher: &mut TestClient, block: &str) -> Vec<i32> {
    destroy(instance, watcher, block).await;
    let drop = |got: &[Seen]| got.iter().any(|s| dropped(s).is_some());
    let mut got = seen_until(watcher, drop).await;
    got.extend(up_to_now(instance, watcher).await);
    got.iter().filter_map(dropped).collect()
}

#[tokio::test]
async fn a_broken_block_and_a_chest_give_what_the_pack_says() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world");
    pack(&path);
    logs::capture();
    // The plugin that claims chests keeps the table of a map chest.
    let claimant = scene::add(plugins::package_of("orewyn_test_loot_fill"));
    let instance = start_plugins(&claimant, &world("survival", 0.5, Some(&path))).await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    let chest = "chest{LootTable:\"minecraft:chests/shipwreck_map\",LootTableSeed:42L}";
    scene::block(&instance, [2, 63, 0], chest);
    ann.wait(500).await;
    ann.use_on([2, 63, 0]).await;
    ann.until(|p| p.open.is_some() && (0..27).any(|slot| p.screen().at(slot).is_some()))
        .await;
    let held: Vec<_> = (0..27).filter_map(|slot| ann.screen().at(slot)).collect();
    // Vanilla splits a stack over the free slots.
    assert!(held.iter().all(|s| s.item == item("stick")), "{held:?}");
    assert_eq!(held.iter().map(|s| s.count).sum::<i32>(), 3);
    drop(ann);

    let mut bob = joined(&instance, "Bob").await;
    assert_eq!(broken(&instance, &mut bob, "dirt").await, [item("diamond")]);
    destroy(&instance, &mut bob, "sand").await;
    nothing_for(&mut bob, 1_000, |s| dropped(s).is_some()).await;

    for named in [
        "data/t/predicate/torn.json",
        "data/t/item_modifier/torn.json",
        "data/t/loot_table/torn.json",
        "data/minecraft/loot_table/blocks/sand.json",
    ] {
        assert!(logs::has_line(&[
            "a file of a data pack is left out",
            named
        ]));
    }
    assert!(logs::has_line(&[
        "data/t/predicate/timed.json",
        "time_check"
    ]));
    assert!(logs::has_line(&["data/t/loot_table/lore.json", "set_lore"]));
    instance.shutdown().await;
}

#[test]
fn a_plugin_reads_and_edits_the_tables_of_the_packs() {
    let dir = tempfile::tempdir().unwrap();
    pack(dir.path());
    let data = common::vanilla::dir();
    let format = orewyn::version::DATA_PACK_FORMAT;
    let packs = Packs::open(&dir.path().join("datapacks"), &Lists::default(), format);
    let content = Content::load(&data, &packs, &|_, _| true).unwrap();
    let book = Book::new(data).with_content(Arc::new(content));

    let dirt = book.vanilla("blocks/dirt").unwrap();
    assert!(dirt.contains("diamond"), "{dirt}");
    assert!(book.vanilla("t:gift").unwrap().contains("t:three"));
    assert!(book.vanilla("blocks/sand").is_err());
    assert!(
        book.vanilla("blocks/stone")
            .unwrap()
            .contains("cobblestone")
    );
    let pool = r#"{"rolls": 1, "entries": [{"type": "item", "name": "apple"}]}"#;
    book.add_pool("test", "blocks/dirt", "extra", pool).unwrap();
    let rolled = book.roll("blocks/dirt", 1).unwrap();
    assert!(
        rolled.contains("diamond") && rolled.contains("apple"),
        "{rolled}"
    );
}
