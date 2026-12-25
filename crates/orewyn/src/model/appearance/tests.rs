#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use std::path::{Path, PathBuf};

use super::names::{CATS, CLIMATES, NAUTILUSES, PROFESSIONS, VILLAGER_TYPES, WOLVES};

fn vanilla() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla/26.4.1")
}

/// The entries of a synchronised registry, from the data pack.
fn entries(registry: &str) -> Vec<String> {
    let dir = vanilla().join("data/minecraft").join(registry);
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|file| {
            let path = file.unwrap().path();
            path.file_stem().unwrap().to_string_lossy().into_owned()
        })
        .collect();
    names.sort();
    names
}

/// The entries of a built-in registry, in the order of their numbers.
fn numbered(registry: &str) -> Vec<String> {
    let report = std::fs::read(vanilla().join("reports/registries.json")).unwrap();
    let report: serde_json::Value = serde_json::from_slice(&report).unwrap();
    let entries = report[registry]["entries"].as_object().unwrap();
    let mut all: Vec<(u64, String)> = entries
        .iter()
        .map(|(name, e)| {
            let name = name.trim_start_matches("minecraft:").to_owned();
            (e["protocol_id"].as_u64().unwrap(), name)
        })
        .collect();
    all.sort();
    all.into_iter().map(|(_, name)| name).collect()
}

#[test]
fn the_names_of_looks_are_those_of_vanilla() {
    if !vanilla().exists() {
        eprintln!("skipped: no data/vanilla (run `cargo xtask extract-data`)");
        return;
    }
    for (registry, names) in [
        ("cat_variant", CATS),
        ("wolf_variant", WOLVES),
        ("cow_variant", CLIMATES),
        ("pig_variant", CLIMATES),
        ("chicken_variant", CLIMATES),
        ("frog_variant", CLIMATES),
        ("zombie_nautilus_variant", NAUTILUSES),
    ] {
        assert_eq!(entries(registry), names, "{registry}");
    }
    assert_eq!(numbered("minecraft:villager_type"), VILLAGER_TYPES);
    assert_eq!(numbered("minecraft:villager_profession"), PROFESSIONS);
}
