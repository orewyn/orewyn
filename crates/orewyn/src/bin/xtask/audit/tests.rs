use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use anyhow::Result;

use super::{Entries, State, TABLES, reference, rows};
use crate::workspace_root;

/// A report of the extracted vanilla data.
fn report(name: &str) -> serde_json::Value {
    let data: PathBuf = workspace_root().join("data/vanilla/26.4.1/reports");
    let report = std::fs::read_to_string(data.join(name)).expect("run `cargo xtask extract-data`");
    serde_json::from_str(&report).unwrap()
}

/// The names that `entries` stands for, without `minecraft:`.
fn names(entries: &Entries) -> Vec<String> {
    let keys = |report: serde_json::Value, pointer: &str| {
        let object = report.pointer(pointer).unwrap().as_object().unwrap();
        object
            .keys()
            .map(|k| k.strip_prefix("minecraft:").unwrap_or(k).to_owned())
            .collect()
    };
    match entries {
        Entries::Registry(name) => keys(report("registries.json"), &format!("/{name}/entries")),
        Entries::Commands => keys(report("commands.json"), "/children"),
        Entries::Mobs => mobs(),
        Entries::BlockClasses => block_classes(),
    }
}

/// The living entities that have no mind.
const NOT_MOBS: [&str; 2] = ["armor_stand", "mannequin"];

/// The living entities that have a mind.
fn mobs() -> Vec<String> {
    let report = report("spawn.json");
    let types = report["types"].as_array().unwrap().iter();
    types
        .map(|t| t["name"].as_str().unwrap().trim_start_matches("minecraft:"))
        .filter(|name| !NOT_MOBS.contains(name))
        .map(str::to_owned)
        .collect()
}

/// The class of each block, once.
fn block_classes() -> Vec<String> {
    let classes: BTreeSet<String> = report("block_classes.json")
        .as_object()
        .unwrap()
        .values()
        .map(|chain| chain[0].as_str().unwrap().to_owned())
        .collect();
    classes.into_iter().collect()
}

/// Whether `name` is what `pattern` says, `*` standing for any text.
fn matches(pattern: &str, name: &str) -> bool {
    let Some((head, rest)) = pattern.split_once('*') else {
        return pattern == name;
    };
    name.strip_prefix(head).is_some_and(|tail| {
        let mut starts = tail.char_indices().map(|(at, _)| at).chain([tail.len()]);
        starts.any(|at| matches(rest, &tail[at..]))
    })
}

/// Every way `table` fails to give each name of `registry` exactly one row.
fn gaps(table: &str, registry: &[&str], root: &Path) -> Result<Vec<String>> {
    let rows = rows(table, root)?;
    let patterns: Vec<&str> = rows.iter().flat_map(|r| r.entries.clone()).collect();
    let mut gaps = Vec::new();
    for name in registry {
        match patterns.iter().filter(|p| matches(p, name)).count() {
            0 => gaps.push(format!("{name} has no row")),
            1 => {}
            _ => gaps.push(format!("{name} is listed twice")),
        }
    }
    let unused = patterns
        .iter()
        .filter(|p| !registry.iter().any(|n| matches(p, n)));
    gaps.extend(unused.map(|p| format!("{p} is not in the registry")));
    Ok(gaps)
}

#[test]
fn every_table_of_the_audit_covers_its_registry() {
    for table in TABLES {
        let entries = names(&table.entries);
        let entries: Vec<&str> = entries.iter().map(String::as_str).collect();
        let gaps = gaps(table.text, &entries, &workspace_root()).unwrap();
        assert!(gaps.is_empty(), "{}: {gaps:#?}", table.title);
    }
}

#[test]
fn an_item_points_at_the_row_of_the_block_it_is() {
    let classes = report("block_classes.json");
    let pointers = include_str!("items.txt")
        .lines()
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| line.split_once(" | ="));
    for (items, class) in pointers {
        for item in items.split_whitespace() {
            let chain = &classes[format!("minecraft:{item}")];
            assert_eq!(chain[0].as_str(), Some(class), "{item}");
        }
    }
}

#[test]
fn a_row_that_points_at_a_block_row_takes_its_owner_and_state() {
    let found = rows("stone | =Block", &workspace_root()).unwrap();
    assert_eq!(found[0].owner, "Orewyn");
    assert!(matches!(found[0].state, State::Done));
    assert!(rows("stone | =NoSuchBlock", &workspace_root()).is_err());
}

#[test]
fn a_gap_of_each_kind_is_reported() {
    let table = "# head\na *_wool | one | done | a test\nred_wool gone | one | other#3 |\n";
    let registry = ["a", "red_wool", "blue_wool", "new"];
    let found = gaps(table, &registry, &workspace_root()).unwrap();
    assert_eq!(
        found,
        [
            "red_wool is listed twice",
            "new has no row",
            "gone is not in the registry",
        ]
    );
}

#[test]
fn a_row_that_says_too_little_is_refused() {
    let lines = [
        "a | one | done |",
        "a | one | none |",
        "a | one | soon |",
        "a | one | #4 |",
        "a | | done | a test",
        " | one | done | a test",
        "a | one | done",
        "a | one | done | `crates/no/such/file.rs`",
    ];
    for line in lines {
        assert!(gaps(line, &["a"], &workspace_root()).is_err(), "{line}");
    }
}

#[test]
fn the_page_needs_no_vanilla_data() {
    let page = reference("", &workspace_root()).unwrap();
    assert!(page.contains("| `block_drops` | Orewyn | done |"));
}
