//! Loading: what the engine does not implement is an error that names it.

use std::path::Path;

use serde_json::{Value, json};

use crate::vanilla::loot::data::{Items, LootData, read_folder};
use crate::vanilla::loot::item::{ItemStack, id};
use crate::vanilla::loot::named::{Library, What};
use crate::vanilla::loot::{LootContext, LootError, LootFiles, LootTables};
use crate::vanilla::worldgen::random::LegacyRandom;

fn load(tables: &[(&str, Value)]) -> Option<Result<LootTables, LootError>> {
    load_with(tables, Library::default(), &orewyn_datapack::Changes::new())
}

fn load_with(
    tables: &[(&str, Value)],
    library: Library,
    packs: &orewyn_datapack::Changes,
) -> Option<Result<LootTables, LootError>> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla/26.4.1");
    if !dir.join("data/minecraft/loot_table").is_dir() {
        eprintln!("data/vanilla/26.4.1 has no loot tables: run `cargo xtask extract-data`");
        return None;
    }
    let content = orewyn_datapack::Content::vanilla(&dir).expect("the vanilla data reads");
    let read = LootFiles::read(&dir).expect("the vanilla loot files read");
    let enchantments = read.enchantments.parse().expect("the enchantments parse");
    let data = LootData::of(read.items, enchantments, &content);
    let data = data.expect("the vanilla loot data loads");
    let files = tables.iter().map(|(n, v)| (id(n), v.clone()));
    let files: Vec<_> = files.collect();
    Some(LootTables::from_json(data, library, files, packs))
}

fn pool(entry: &Value) -> Value {
    json!({ "pools": [{ "rolls": 1, "entries": [entry] }] })
}

fn item(extra: (&str, Value)) -> Value {
    let mut entry = json!({ "type": "item", "name": "stick" });
    if let Some(map) = entry.as_object_mut() {
        map.insert(extra.0.to_owned(), extra.1);
    }
    pool(&entry)
}

#[test]
fn unknown_data_is_an_error_that_names_it() {
    let cases = [
        (
            item(("modifier", json!({ "type": "set_lore" }))),
            "set_lore",
        ),
        (
            item(("condition", json!({ "type": "time_check" }))),
            "time_check",
        ),
        (pool(&json!({ "type": "slots" })), "slots"),
        (item(("colour", json!("red"))), "colour"),
        (
            item((
                "modifier",
                json!({ "type": "set_count", "count": 1, "extra": 0 }),
            )),
            "extra",
        ),
        (
            json!({ "pools": [{ "rolls": { "type": "score" }, "entries": [] }] }),
            "score",
        ),
    ];
    for (table, name) in cases {
        let Some(result) = load(&[("test", table)]) else {
            return;
        };
        let found = matches!(&result, Err(LootError::Unsupported { name: n, .. })
            if n.ends_with(name));
        assert!(found, "{name}: {result:?}");
    }
}

#[test]
fn bad_references_are_errors() {
    let reference = |to: &str| pool(&json!({ "type": "loot_table", "value": to }));
    let cases = [
        vec![("a", reference("missing"))],
        vec![("a", reference("b")), ("b", reference("a"))],
        vec![("a", item(("condition", json!("no_such_predicate"))))],
        vec![(
            "a",
            pool(&json!({ "type": "item", "name": "no_such_item" })),
        )],
    ];
    for tables in cases {
        let Some(result) = load(&tables) else {
            return;
        };
        assert!(
            matches!(result, Err(LootError::Invalid { .. })),
            "{result:?}"
        );
    }
}

#[test]
fn packs_cannot_make_a_table_cost_without_end() {
    let tables = [("a", item(("condition", json!("p0"))))];
    // Thirty predicates that each name the next one twice: 2^30 conditions if all are copied.
    let mut predicates = orewyn_datapack::Changes::new();
    for n in 0..30 {
        let next = format!("minecraft:p{}", n + 1);
        let file = json!({ "type": "all_of", "terms": [next, next] });
        predicates.insert(format!("minecraft:p{n}"), Some(file));
    }
    let end = json!({ "type": "all_of", "terms": [] });
    predicates.insert("minecraft:p30".to_owned(), Some(end));
    let again = pool(&json!({ "type": "loot_table", "value": "b" }));
    let packs = [("minecraft:b".to_owned(), Some(again))].into();
    let mut library = Library::default();
    library.packs(What::Predicate, &predicates);
    let Some(result) = load_with(&tables, library, &packs) else {
        return;
    };
    let loaded = result.expect("a pack that nests too deep still loads");
    let mut out = Vec::new();
    let mut random = LegacyRandom::new(1);
    let table = loaded.get("minecraft:b").expect("b is a table");
    loaded
        .roller()
        .roll(table, &LootContext::default(), &mut random, &mut out);
    assert!(out.is_empty());
}

#[test]
fn a_roll_gives_a_bounded_number_of_stacks() {
    let many = json!({ "type": "item", "name": "diamond_sword",
        "modifier": { "type": "set_count", "count": 4096 } });
    let table = json!({ "pools": [{ "rolls": 4096, "entries": [many] }] });
    let Some(result) = load(&[("a", table)]) else {
        return;
    };
    let loaded = result.expect("the table loads");
    let table = loaded.get("minecraft:a").expect("a is a table");
    let mut out = Vec::new();
    let mut random = LegacyRandom::new(1);
    loaded
        .roller()
        .roll(table, &LootContext::default(), &mut random, &mut out);
    assert_eq!(out.len(), 4096);
}

#[test]
fn a_component_at_the_default_of_its_item_is_no_change() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla/26.4.1");
    if !dir.join("reports/items").is_dir() {
        eprintln!("data/vanilla/26.4.1 has no item reports: run `cargo xtask extract-data`");
        return;
    }
    let items = Items::load(&dir).expect("the item reports load");
    let reports = read_folder(&dir.join("reports/items")).expect("the item reports read");
    let mut checked = 0;
    for (name, report) in reports {
        let defaults = report["components"].as_object().expect("components");
        let mut stack = ItemStack::new(name, 1);
        for (key, value) in defaults {
            stack.set(key, value.clone());
        }
        checked += stack.components.len();
        items.strip_defaults(&mut stack);
        assert!(stack.components.is_empty(), "{stack:?}");
        for (key, value) in defaults {
            stack.set(key, json!([value]));
        }
        items.strip_defaults(&mut stack);
        assert_eq!(stack.components.len(), defaults.len(), "{}", stack.item);
    }
    assert!(checked > 10_000, "{checked} default components");
}
