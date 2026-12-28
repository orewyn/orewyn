//! Upgrades the old worlds that `cargo xtask reference-upgrades` recorded and compares
//! them with vanilla's upgrade of the same worlds. Without them it says so and passes, unless
//! `OREWYN_PARITY_REQUIRE` is set (the full check).
#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "a test reports through panics and messages"
)]

use crate::storage::common::layout::upgrade_files;
use crate::storage::common::recordings;
use crate::storage::diff;

use std::path::Path;

use orewyn::model::world_upgrade::UPGRADE_CHUNK;
use orewyn::protocol::{Nbt, NbtCompound};
use orewyn::storage::anvil::RegionFile;
use orewyn::storage::upgrade::VanillaUpgrade;

/// How many differences a failure shows.
const SHOWN: usize = 20;

pub(super) fn version_of(chunk: &NbtCompound) -> i32 {
    match chunk.get("DataVersion") {
        Some(Nbt::Int(v)) => *v,
        other => panic!("no DataVersion: {other:?}"),
    }
}

/// The differences of every chunk of one region file, and how many chunks it compared.
fn region(input: &Path, expected: &Path, out: &mut Vec<String>) -> usize {
    let mut old = RegionFile::open(input).unwrap();
    let mut new = RegionFile::open(expected).unwrap();
    let mut seen = 0;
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
        seen += 1;
    }
    seen
}

pub(super) fn report(world: &Path, out: &[String]) {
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
    for world in recordings::upgrades() {
        let mut out = Vec::new();
        let mut seen = 0;
        for (old, new) in upgrade_files(&world, "region") {
            seen += region(&old, &new, &mut out);
        }
        report(&world, &out);
        assert!(seen > 0, "{}: no chunk compared", world.display());
    }
}

#[path = "reference/level.rs"]
mod level;
