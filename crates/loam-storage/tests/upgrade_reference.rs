//! Upgrades the old worlds that `cargo xtask reference-upgrades` recorded and compares
//! them with vanilla's upgrade of the same worlds. Without them it says so and passes.
#![expect(
    clippy::unwrap_used,
    clippy::print_stderr,
    clippy::panic,
    reason = "a test reports through panics and messages"
)]

#[path = "reference/diff.rs"]
mod diff;

use std::path::{Path, PathBuf};

use loam_protocol::{Nbt, NbtCompound};
use loam_storage::anvil::RegionFile;
use loam_storage::upgrade::VanillaUpgrade;
use loam_world::provider::UPGRADE_CHUNK;

/// Where the old layout and the new one keep the region files of each dimension.
const DIMENSIONS: [(&str, &str); 3] = [
    ("region", "overworld"),
    ("DIM-1/region", "the_nether"),
    ("DIM1/region", "the_end"),
];
/// How many differences a failure shows.
const SHOWN: usize = 20;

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

fn version_of(chunk: &NbtCompound) -> i32 {
    match chunk.get("DataVersion") {
        Some(Nbt::Int(v)) => *v,
        other => panic!("no DataVersion: {other:?}"),
    }
}

/// The differences of every chunk of one region file.
fn region(input: &Path, expected: &Path, out: &mut Vec<String>) {
    let mut old = RegionFile::open(input).unwrap();
    let mut new = RegionFile::open(expected).unwrap();
    for (x, z) in old.chunks() {
        let mut chunk = old.read_nbt(x, z).unwrap().unwrap();
        let what = format!("{} chunk {x},{z}", input.display());
        let Some(want) = new.read_nbt(x, z).unwrap() else {
            out.push(format!("{what}: not in vanilla's upgrade"));
            continue;
        };
        let from = version_of(&chunk);
        VanillaUpgrade::new(version_of(&want))
            .upgrade_nbt(UPGRADE_CHUNK, from, &mut chunk)
            .unwrap();
        diff::compare(&what, &Nbt::Compound(chunk), &Nbt::Compound(want), out);
    }
}

fn report(world: &Path, out: &[String]) {
    let shown = out.iter().take(SHOWN).cloned().collect::<Vec<_>>();
    assert!(
        out.is_empty(),
        "{}: {} differences, the first:\n{}",
        world.display(),
        out.len(),
        shown.join("\n")
    );
}

#[test]
fn upgraded_chunks_equal_vanillas() {
    for world in references() {
        let mut out = Vec::new();
        for (old, dimension) in DIMENSIONS {
            let new = world.join(format!("forced/dimensions/minecraft/{dimension}/region"));
            let Ok(files) = std::fs::read_dir(world.join("input").join(old)) else {
                continue;
            };
            for file in files.flatten() {
                region(&file.path(), &new.join(file.file_name()), &mut out);
            }
        }
        report(&world, &out);
    }
}

#[path = "reference/level.rs"]
mod level;
