use std::path::{Path, PathBuf};

use anyhow::Result;

use super::{TABLES, reference, rows};
use crate::workspace_root;

/// The entries of a registry of the extracted vanilla data, without `minecraft:`.
fn registry(name: &str) -> Vec<String> {
    let data: PathBuf = workspace_root().join("data/vanilla/26.4.1/reports/registries.json");
    let report = std::fs::read_to_string(data).expect("run `cargo xtask extract-data`");
    let report: serde_json::Value = serde_json::from_str(&report).unwrap();
    let entries = report[name]["entries"].as_object().unwrap();
    entries
        .keys()
        .map(|k| k.strip_prefix("minecraft:").unwrap_or(k).to_owned())
        .collect()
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
        let entries = registry(table.registry);
        let entries: Vec<&str> = entries.iter().map(String::as_str).collect();
        let gaps = gaps(table.text, &entries, &workspace_root()).unwrap();
        assert!(gaps.is_empty(), "{}: {gaps:#?}", table.title);
    }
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
