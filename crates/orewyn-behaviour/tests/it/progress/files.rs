//! Vanilla's per-player files.

use crate::progress::common;

use common::{at, id};
use orewyn_behaviour::progress::{Catalogue, DATA_VERSION, Progress, Tags, Timestamp};
use orewyn_model::model::statistics::{StatType, Statistics};
use serde_json::{Value, json};

fn json(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

#[test]
fn advancements_keep_their_meaning() {
    let c = common::tree();
    let file = json!({
        "minecraft:story/root": {
            "criteria": {"crafting_table": "2026-12-01 10:30:00 +0100"},
            "done": true,
        },
        "minecraft:adventure/adventuring_time": {
            "criteria": {"minecraft:plains": "2026-12-02 00:00:01 -0800"},
            "done": false,
        },
        "someplugin:gone": {"criteria": {"a": "2026-12-02 00:00:01 +0000"}, "done": true},
        "DataVersion": DATA_VERSION,
    });
    let mut p = Progress::from_json(&c, &file.to_string()).unwrap();
    assert_eq!(json(&p.to_json(&c)), file);
    let root = c.find(&id("story/root")).unwrap();
    assert!(p.is_done(root));
    let update = p.take_update(&c).unwrap();
    assert!(update.reset && update.added.contains(&root));
    assert!(update.progress.iter().any(|e| e.advancement == root));
}

#[test]
fn stale_criteria_are_dropped_and_done_is_recomputed() {
    let c = common::tree();
    let file = json!({"minecraft:story/root": {
        "criteria": {"removed": "2026-12-01 10:30:00 +0100"}, "done": true,
    }});
    let p = Progress::from_json(&c, &file.to_string()).unwrap();
    assert!(!p.is_done(c.find(&id("story/root")).unwrap()));
    assert_eq!(json(&p.to_json(&c)), json!({"DataVersion": DATA_VERSION}));
    assert!(Progress::from_json(&c, "[]").is_err());
    let bad = json!({"minecraft:story/root": {"criteria": {"crafting_table": "now"}}});
    assert!(Progress::from_json(&c, &bad.to_string()).is_err());
}

#[test]
fn a_granted_time_is_written_as_vanilla_writes_it() {
    let c = common::tree();
    let mut p = Progress::new(&c);
    let root = c.find(&id("story/root")).unwrap();
    assert!(p.grant_all(&c, root, Timestamp::utc(at(0).epoch_seconds)));
    let saved = json(&p.to_json(&c));
    assert_eq!(
        saved["minecraft:story/root"]["criteria"]["crafting_table"],
        "2023-11-14 22:13:20 +0000"
    );
}

#[test]
fn statistics_round_trip_and_report_changes() {
    let file = json!({"stats": {
        "minecraft:mined": {"minecraft:stone": 12},
        "minecraft:custom": {"minecraft:jump": 3, "minecraft:play_time": 2_147_483_647},
    }, "DataVersion": DATA_VERSION});
    let (mut s, dropped) = Statistics::from_json(&file.to_string()).unwrap();
    assert!(dropped.is_empty());
    assert_eq!(json(&s.to_json(i32::try_from(DATA_VERSION).unwrap())), file);
    assert!(s.take_changes().is_empty());
    s.add(StatType::Custom, "minecraft:play_time", 5);
    s.add(StatType::Used, "minecraft:stick", 2);
    assert_eq!(s.get(StatType::Custom, "minecraft:play_time"), i32::MAX);
    assert_eq!(s.take_changes().len(), 2);
    s.mark_all_changed();
    assert_eq!(s.take_changes().len(), 4);
    let odd = json!({"stats": {"minecraft:nope": {}}});
    assert_eq!(
        Statistics::from_json(&odd.to_string()).unwrap().1,
        ["minecraft:nope"]
    );
    assert!(Statistics::from_json(r#"{"stats":{"mined":{"stone":"x"}}}"#).is_err());
}

#[test]
fn statistic_types_and_the_data_version_are_vanilla_s() {
    let Some(registries) = common::registries() else {
        return;
    };
    let types = registries["minecraft:stat_type"]["entries"]
        .as_object()
        .unwrap();
    let mut want: Vec<_> = types.keys().cloned().collect();
    let mut have: Vec<_> = StatType::ALL
        .iter()
        .map(|t| format!("minecraft:{}", t.name()))
        .collect();
    want.sort();
    have.sort();
    assert_eq!(have, want);
    let version = std::fs::read_to_string(common::data().join("version.json")).unwrap();
    assert_eq!(json(&version)["world_version"], DATA_VERSION);
}

/// The files in `tests/fixtures/player-files` are what the vanilla 26.4.1 server wrote for a
/// player who was granted advancements, given a recipe and damaged.
fn recorded(text: &str) -> Value {
    let mut file = json(text);
    // A later Minecraft version writes another number; the rest must stay as it is.
    file.as_object_mut().unwrap().remove("DataVersion");
    file
}

#[test]
fn the_files_that_vanilla_wrote_are_saved_as_they_were() {
    let advancements = include_str!("../../fixtures/player-files/advancements.json");
    let statistics = include_str!("../../fixtures/player-files/stats.json");
    let (s, dropped) = Statistics::from_json(statistics).unwrap();
    assert!(dropped.is_empty());
    let version = i32::try_from(DATA_VERSION).unwrap();
    assert_eq!(recorded(&s.to_json(version)), recorded(statistics));

    let c = as_the_file_names_them(advancements);
    let p = Progress::from_json(&c, advancements).unwrap();
    // Read as advancements, not only carried along as unknown entries.
    assert!(p.is_done(c.find(&id("recipes/decorations/torch")).unwrap()));
    assert_eq!(recorded(&p.to_json(&c)), recorded(advancements));
}

/// A catalogue with each advancement and criterion that a player file names.
fn as_the_file_names_them(file: &str) -> Catalogue {
    let Value::Object(entries) = json(file) else {
        panic!("not a player file");
    };
    let files = entries.into_iter().filter_map(|(name, entry)| {
        let earned = entry.get("criteria")?.as_object()?;
        // One that is not done waits for a criterion that the file does not name.
        let missing = (entry["done"] == false).then(|| "not_yet".to_owned());
        let criteria: serde_json::Map<_, _> = (earned.keys().cloned().chain(missing))
            .map(|c| (c, serde_json::json!({"trigger": "minecraft:impossible"})))
            .collect();
        Some((id(&name), serde_json::json!({ "criteria": criteria })))
    });
    Catalogue::from_json(files, &Tags::default()).unwrap()
}
