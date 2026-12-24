//! Compares the entities of upgraded reference entity chunks with vanilla's upgrade of
//! the same worlds (`cargo xtask reference-upgrades`). Without them it says so and
//! passes.
#![expect(
    clippy::unwrap_used,
    clippy::print_stderr,
    clippy::panic,
    reason = "a test reports through panics and messages"
)]

use crate::storage::common::recordings;
use crate::storage::diff;

use std::collections::BTreeMap;
use std::path::Path;

use orewyn::protocol::{Nbt, NbtCompound};
use orewyn::storage::anvil::RegionFile;
use orewyn::storage::upgrade::VanillaUpgrade;
use orewyn_shared::world::provider::UPGRADE_ENTITIES;

/// The entity directories of an old world, and the dimension of each.
const DIMENSIONS: [(&str, &str); 3] = [
    ("entities", "overworld"),
    ("DIM-1/entities", "the_nether"),
    ("DIM1/entities", "the_end"),
];
/// How many differences a failure shows.
const SHOWN: usize = 40;
/// Keys that vanilla's raw upgrade (`forced`) leaves behind after the step that moved
/// their value elsewhere: the server never reads them and drops them when it saves
/// (`expected` has none). Ignored only where ours lacks the key and the data is from
/// before that step.
const STALE: [(&str, i32); 8] = [
    // The cat's variant number, now `variant`.
    ("CatType", 3086),
    // The trident's stack, now `item`.
    ("Trident", 3685),
    // The boat's wood, now in its `id`.
    ("Type", 4067),
    // The equipment lists and slots, now `equipment`.
    ("ArmorItems", 4301),
    ("HandItems", 4301),
    ("saddle", 4301),
    ("body_armor_item", 4301),
    // The cloud's particle, now `custom_particle`.
    ("Particle", 4420),
];

/// Whether `line` is a difference that [`STALE`] explains, for data of `from`.
fn stale(line: &str, from: i32) -> bool {
    STALE
        .iter()
        .any(|(key, step)| from < *step && line.contains(&format!(".{key}: ours None,")))
}

/// The entities of an entity chunk, by UUID.
fn by_uuid(chunk: &NbtCompound) -> BTreeMap<String, Nbt> {
    let Some(Nbt::List(list)) = chunk.get("Entities") else {
        return BTreeMap::new();
    };
    list.items()
        .iter()
        .map(|e| {
            let c = e.as_compound().unwrap();
            (format!("{:?}", c.get("UUID").unwrap()), e.clone())
        })
        .collect()
}

fn data_version(chunk: &NbtCompound) -> i32 {
    match chunk.get("DataVersion") {
        Some(Nbt::Int(v)) => *v,
        other => panic!("no DataVersion: {other:?}"),
    }
}

/// Compares one region file and returns how many entities vanilla wrote at the top
/// level. Passengers are compared inside their vehicle.
fn region(input: &Path, expected: &Path, out: &mut Vec<String>) -> usize {
    let mut old = RegionFile::open(input).unwrap();
    let mut new = RegionFile::open(expected).unwrap();
    let mut seen = 0;
    for (x, z) in old.chunks() {
        let mut chunk = old.read_nbt(x, z).unwrap().unwrap();
        let Some(want) = new.read_nbt(x, z).unwrap() else {
            out.push(format!("chunk {x},{z}: not in vanilla's upgrade"));
            continue;
        };
        let from = data_version(&chunk);
        let to = data_version(&want);
        // `--forceUpgrade` leaves a few entity chunks as they were: nothing to compare
        // with. The fixture's count is checked by the caller.
        if to == from && chunk == want {
            continue;
        }
        VanillaUpgrade::new(to)
            .upgrade_nbt(UPGRADE_ENTITIES, from, &mut chunk)
            .unwrap();
        assert_eq!(data_version(&chunk), to);
        assert_eq!(chunk.get("Position"), want.get("Position"));
        let before = out.len();
        let mut ours = by_uuid(&chunk);
        for (uuid, theirs) in by_uuid(&want) {
            seen += 1;
            let id = theirs.as_compound().and_then(|c| c.get("id")).cloned();
            let what = format!("chunk {x},{z} {:?}", id.as_ref().and_then(Nbt::as_str));
            match ours.remove(&uuid) {
                Some(mine) => diff::compare(&what, &mine, &theirs, out),
                None => out.push(format!("{what}: missing: {theirs:?}")),
            }
        }
        let new = out.split_off(before);
        out.extend(new.into_iter().filter(|line| !stale(line, from)));
        out.extend(
            ours.values()
                .map(|e| format!("chunk {x},{z}: extra: {e:?}")),
        );
    }
    seen
}

#[test]
fn upgraded_entities_equal_vanillas() {
    let mut failed = Vec::new();
    for world in recordings::upgrades() {
        let mut out = Vec::new();
        let mut seen = 0;
        for (old, dimension) in DIMENSIONS {
            let current = format!("dimensions/minecraft/{dimension}/entities");
            let new = world.join("forced").join(&current);
            // Worlds since 26.1 already have the current layout.
            let input = world.join("input");
            let Ok(files) = std::fs::read_dir(input.join(&current))
                .or_else(|_| std::fs::read_dir(input.join(old)))
            else {
                continue;
            };
            for file in files.flatten() {
                if file.metadata().unwrap().len() > 0 {
                    seen += region(&file.path(), &new.join(file.file_name()), &mut out);
                }
            }
        }
        eprintln!("{}: {seen} entities compared", world.display());
        // The fixture summons far more than this: fewer means it did not record.
        assert!(seen > 100, "{}: only {seen} entities", world.display());
        if !out.is_empty() {
            let shown: Vec<&str> = out.iter().take(SHOWN).map(String::as_str).collect();
            failed.push(format!(
                "{}: {} differences, the first:\n{}",
                world.display(),
                out.len(),
                shown.join("\n")
            ));
        }
    }
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}
