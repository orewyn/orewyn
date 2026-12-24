//! Every entity type of the vanilla registry has exactly one milestone
//! (`coverage/entity-types.txt`, milestone 0.3.3).
#![allow(clippy::unwrap_used, reason = "a test file")]

use std::path::PathBuf;

use orewyn::storage::anvil::coverage::{Problem, check, parse};

const TABLE: &str = include_str!("../../../coverage/storage/entity-types.txt");

/// The milestones that build entity types.
fn allowed(milestone: &str) -> bool {
    let third = milestone
        .strip_prefix("0.3.")
        .is_some_and(|n| matches!(n.parse(), Ok(0..=7_u8)));
    third || ["0.4.1", "0.5.0", "0.5.2"].contains(&milestone)
}

/// The registry of the extracted vanilla data.
fn registry() -> Option<Vec<String>> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla");
    let mut versions: Vec<_> = std::fs::read_dir(root).ok()?.flatten().collect();
    versions.sort_by_key(std::fs::DirEntry::file_name);
    let report = versions
        .into_iter()
        .rev()
        .find_map(|v| std::fs::read_to_string(v.path().join("reports/registries.json")).ok())?;
    let report: serde_json::Value = serde_json::from_str(&report).unwrap();
    let entries = report["minecraft:entity_type"]["entries"]
        .as_object()
        .unwrap();
    Some(
        entries
            .keys()
            .map(|k| k.strip_prefix("minecraft:").unwrap_or(k).to_owned())
            .collect(),
    )
}

#[test]
fn every_entity_type_has_one_milestone() {
    let Some(registry) = registry() else {
        eprintln!("skipped: no data/vanilla (run `cargo xtask extract-data`)");
        return;
    };
    let problems = check(TABLE, registry.iter().map(String::as_str), &allowed);
    assert!(problems.is_empty(), "{problems:#?}");
}

#[test]
fn the_table_is_well_formed_without_vanilla_data() {
    let (entries, problems) = parse(TABLE, &allowed);
    assert!(problems.is_empty(), "{problems:#?}");
    assert_eq!(entries.len(), 163);
}

#[test]
fn the_check_reports_every_kind_of_gap() {
    let table = "# head\n a 0.3.0 # note\nb 0.9.9\na 0.3.1\nc\nd 0.3.0 extra\nold 0.4.1\n";
    let problems = check(table, ["a", "b", "new"], &allowed);
    let expected = [
        Problem::BadMilestone {
            name: "b".into(),
            milestone: "0.9.9".into(),
        },
        Problem::Duplicate("a".into()),
        Problem::BadLine(5),
        Problem::BadLine(6),
        Problem::Missing("new".into()),
        Problem::Unknown("old".into()),
    ];
    assert_eq!(problems, expected);
    assert_eq!(check("a 0.5.2", ["a"], &allowed), Vec::new());
}
