//! `coverage.txt` names every block class of vanilla with its family.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use std::collections::BTreeMap;
use std::path::PathBuf;

use orewyn::vanilla::blocks::VanillaBlocks;

fn data() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla/26.4.1")
}

#[test]
fn every_block_of_the_registry_is_listed_with_its_family() {
    let rules = VanillaBlocks::load(&data()).unwrap();
    let report = std::fs::read_to_string(data().join("reports/block_classes.json")).unwrap();
    let classes: BTreeMap<String, Vec<String>> = serde_json::from_str(&report).unwrap();
    let table: BTreeMap<&str, &str> = include_str!("../../../../src/vanilla/blocks/coverage.txt")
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

/// The names of the blocks that the recorded cases show vanilla changing.
fn recorded_blocks() -> std::collections::BTreeSet<String> {
    fn states<'a>(v: &'a serde_json::Value, out: &mut Vec<&'a str>) {
        match v {
            serde_json::Value::String(s) if s.starts_with("minecraft:") => out.push(s),
            serde_json::Value::Array(all) => all.iter().for_each(|v| states(v, out)),
            serde_json::Value::Object(all) => all.values().for_each(|v| states(v, out)),
            _ => {}
        }
    }
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/vanilla/blocks/recordings");
    let mut blocks = std::collections::BTreeSet::new();
    for file in std::fs::read_dir(dir).unwrap() {
        let text = std::fs::read_to_string(file.unwrap().path()).unwrap();
        let recording: serde_json::Value = serde_json::from_str(&text).unwrap();
        let mut found = Vec::new();
        states(&recording["steps"], &mut found);
        let name = |s: &str| s.split('[').next().unwrap_or(s).to_owned();
        blocks.extend(found.into_iter().map(name));
    }
    blocks
}

/// Every family has a case recorded from vanilla, which the runner of `orewyn` plays.
#[test]
fn every_family_has_a_recorded_case() {
    let rules = VanillaBlocks::load(&data()).unwrap();
    let recorded: std::collections::BTreeSet<&str> = recorded_blocks()
        .iter()
        .filter_map(|block| rules.family_of(block))
        .collect();
    let missing: std::collections::BTreeSet<&str> =
        include_str!("../../../../src/vanilla/blocks/coverage.txt")
            .lines()
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .filter_map(|l| l.split(' ').nth(1))
            .filter(|family| !recorded.contains(family))
            .collect();
    assert!(missing.is_empty(), "no case places a block of {missing:?}");
}
