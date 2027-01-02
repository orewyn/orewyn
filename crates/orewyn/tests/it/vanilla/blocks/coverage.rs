//! `coverage.txt` names every block class of vanilla with its family.

use std::collections::BTreeMap;
use std::path::PathBuf;

use orewyn::vanilla::blocks::VanillaBlocks;
use serde_json::Value;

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

/// The names of the blocks that the recorded cases show vanilla changing, or removing while the
/// player broke another block, such as a cake whose support goes.
fn recorded_blocks() -> std::collections::BTreeSet<String> {
    fn states<'a>(v: &'a Value, out: &mut Vec<&'a str>) {
        match v {
            Value::String(s) if s.starts_with("minecraft:") => out.push(s),
            Value::Array(all) => all.iter().for_each(|v| states(v, out)),
            Value::Object(all) => all.values().for_each(|v| states(v, out)),
            _ => {}
        }
    }
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/vanilla/blocks");
    let read = |path: PathBuf| -> Value {
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
    };
    let mut blocks = std::collections::BTreeSet::new();
    for file in std::fs::read_dir(dir.join("recordings")).unwrap() {
        let path = file.unwrap().path();
        let case = read(dir.join("cases").join(path.file_name().unwrap()));
        let recording = read(path);
        let mut found = Vec::new();
        states(&recording["steps"], &mut found);
        found.extend(removed(&case, &recording["steps"]));
        let name = |s: &str| s.split('[').next().unwrap_or(s).to_owned();
        blocks.extend(found.into_iter().map(name));
    }
    blocks
}

/// The blocks that `case` places, which no step of it breaks and vanilla still turned into air.
fn removed<'a>(case: &'a Value, steps: &Value) -> Vec<&'a str> {
    let broken: Vec<&Value> = list(&case["steps"])
        .filter(|s| s["do"] == "break")
        .map(|s| &s["at"])
        .collect();
    let gone: Vec<&Value> = list(steps)
        .flat_map(list)
        .filter(|change| change[3] == "minecraft:air")
        .collect();
    let went = |at: &Value| gone.iter().any(|c| (0..3).all(|i| c[i] == at[i]));
    list(&case["blocks"])
        .filter(|b| !broken.contains(&&b["at"]) && went(&b["at"]))
        .filter_map(|b| b["state"].as_str())
        .collect()
}

fn list(v: &Value) -> impl Iterator<Item = &Value> {
    v.as_array().into_iter().flatten()
}

/// The families that no recording shows (ADR-3500).
const EXEMPT: [&str; 5] = [
    // `support.rs` covers what breaks them or turns them to dirt (ADR-1537).
    "CactusBlock",
    // Only a hopper fills one in the core, which `composters.rs` covers.
    "ComposterBlock",
    "FarmlandBlock",
    "PathBlock",
    "SugarCaneBlock",
];

/// Every family has a case recorded from vanilla, which the runner of `orewyn` plays, but for
/// exactly those of [`EXEMPT`].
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
    let exempt = std::collections::BTreeSet::from(EXEMPT);
    assert_eq!(
        missing, exempt,
        "the families that no case places a block of"
    );
}
