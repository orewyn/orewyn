//! Loading: what the engine does not implement is an error that names it.

use std::path::Path;

use serde_json::{Value, json};

use crate::vanilla::loot::data::LootData;
use crate::vanilla::loot::item::id;
use crate::vanilla::loot::{LootError, LootTables};

fn load(tables: &[(&str, Value)]) -> Option<Result<LootTables, LootError>> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla/26.4.1");
    if !dir.join("data/minecraft/loot_table").is_dir() {
        eprintln!("data/vanilla/26.4.1 has no loot tables: run `cargo xtask extract-data`");
        return None;
    }
    let content = orewyn_datapack::Content::vanilla(&dir).expect("the vanilla data reads");
    let data = LootData::load(&dir, &content).expect("the vanilla loot data loads");
    let files = tables.iter().map(|(n, v)| (id(n), v.clone()));
    let files: Vec<_> = files.collect();
    Some(LootTables::from_json(data, Vec::new(), &files))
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
