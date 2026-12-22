//! Compares the block entities of upgraded reference chunks with vanilla's upgrade of
//! the same worlds (`cargo xtask reference-upgrades`). Without them it says so and
//! passes.
#![expect(
    clippy::unwrap_used,
    clippy::print_stderr,
    clippy::panic,
    reason = "a test reports through panics and messages"
)]

#[path = "reference/diff.rs"]
mod diff;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use loam_protocol::{Nbt, NbtCompound};
use loam_storage::anvil::RegionFile;
use loam_storage::upgrade::VanillaUpgrade;
use loam_world::provider::UPGRADE_CHUNK;

/// The region directories of an old world, and the dimension of each.
const DIMENSIONS: [(&str, &str); 3] = [
    ("region", "overworld"),
    ("DIM-1/region", "the_nether"),
    ("DIM1/region", "the_end"),
];

fn references() -> Vec<PathBuf> {
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla/26.4.1/reference/upgrade");
    let Ok(entries) = std::fs::read_dir(&root) else {
        eprintln!("skipped: no reference worlds in {}", root.display());
        return Vec::new();
    };
    entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.join("manifest.json").is_file())
        .collect()
}

/// The block entities of a chunk, by position.
fn by_position(chunk: &NbtCompound) -> BTreeMap<String, Nbt> {
    let Some(Nbt::List(list)) = chunk.get("block_entities") else {
        return BTreeMap::new();
    };
    list.items()
        .iter()
        .filter_map(|e| {
            let c = e.as_compound()?;
            let at = format!("{:?},{:?},{:?}", c.get("x"), c.get("y"), c.get("z"));
            Some((at, e.clone()))
        })
        .collect()
}

/// Compares one region file and returns how many block entities vanilla wrote.
fn region(input: &Path, expected: &Path, out: &mut Vec<String>) -> usize {
    let mut old = RegionFile::open(input).unwrap();
    let mut new = RegionFile::open(expected).unwrap();
    let mut seen = 0;
    for (x, z) in old.chunks() {
        let mut chunk = old.read_nbt(x, z).unwrap().unwrap();
        let Some(want) = new.read_nbt(x, z).unwrap() else {
            continue;
        };
        let (Some(Nbt::Int(from)), Some(Nbt::Int(to))) =
            (chunk.get("DataVersion"), want.get("DataVersion"))
        else {
            panic!("chunk {x},{z} has no DataVersion");
        };
        let (from, to) = (*from, *to);
        VanillaUpgrade::new(to)
            .upgrade_nbt(UPGRADE_CHUNK, from, &mut chunk)
            .unwrap();
        let mut ours = by_position(&chunk);
        for (at, theirs) in by_position(&want) {
            seen += 1;
            let what = format!("{} chunk {x},{z} at {at}", input.display());
            match ours.remove(&at) {
                Some(mine) => diff::compare(&what, &mine, &theirs, out),
                None => out.push(format!("{what}: missing: {theirs:?}")),
            }
        }
        out.extend(
            ours.keys()
                .map(|at| format!("chunk {x},{z}: extra at {at}")),
        );
    }
    seen
}

#[test]
fn upgraded_block_entities_equal_vanillas() {
    for world in references() {
        let mut out = Vec::new();
        let mut seen = 0;
        for (old, dimension) in DIMENSIONS {
            let new = world.join(format!("forced/dimensions/minecraft/{dimension}/region"));
            let Ok(files) = std::fs::read_dir(world.join("input").join(old)) else {
                continue;
            };
            for file in files.flatten() {
                seen += region(&file.path(), &new.join(file.file_name()), &mut out);
            }
        }
        eprintln!("{}: {seen} block entities compared", world.display());
        assert!(
            out.is_empty(),
            "{}: {} differences, the first:\n{}",
            world.display(),
            out.len(),
            out.iter().take(20).cloned().collect::<Vec<_>>().join("\n")
        );
    }
}
