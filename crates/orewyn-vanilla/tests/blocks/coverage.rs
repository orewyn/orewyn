//! `coverage.txt` names every block class of vanilla with its family.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use std::collections::BTreeMap;
use std::path::PathBuf;

use orewyn_vanilla::blocks::VanillaBlocks;

fn data() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla/26.4.1")
}

#[test]
fn every_block_of_the_registry_is_listed_with_its_family() {
    let rules = VanillaBlocks::load(&data()).unwrap();
    let report = std::fs::read_to_string(data().join("reports/block_classes.json")).unwrap();
    let classes: BTreeMap<String, Vec<String>> = serde_json::from_str(&report).unwrap();
    let table: BTreeMap<&str, &str> = include_str!("../../src/blocks/coverage.txt")
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| {
            let mut words = l.split(' ');
            (words.next().unwrap(), words.next().unwrap())
        })
        .collect();
    let mut wrong = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for (block, chain) in &classes {
        let own = chain[0].as_str();
        seen.insert(own);
        let family = rules.family_of(block).unwrap();
        if table.get(own) != Some(&family) {
            wrong.push(format!("{block}: {own} {family}"));
        }
    }
    wrong.extend(
        table
            .keys()
            .filter(|c| !seen.contains(*c))
            .map(|c| format!("no block is of class {c}")),
    );
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
