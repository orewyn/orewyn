//! New terrain next to an upgraded world against what the vanilla server generated there with
//! empty feature lists (`cargo xtask reference-upgrades`): every block and biome of the chunks
//! within reach of the old ones. Without a recording the test says so and passes, unless
//! `OREWYN_PARITY_REQUIRE` is set.
#![allow(clippy::unwrap_used, reason = "a test file")]

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

use orewyn::storage::anvil::{AnvilStorage, WorldFolder};
use orewyn::vanilla::worldgen::stem::Stem;
use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::provider::WorldStorage;

use crate::common::recordings;
use crate::storage::anvil_storage::overworld;
use crate::storage::parity::{self, Case, read_json};

/// The seed of every upgrade recording.
const SEED: i64 = 12_345;

fn corner(manifest: &serde_json::Value, key: &str) -> i32 {
    i32::try_from(manifest[key][0].as_i64().unwrap()).unwrap()
}

/// The blocks and biome cells that differ, over the chunks around the old ones; `None` when
/// no stored chunk is old, so there is nothing to blend with.
fn compare(case: &Case, reference: &Path, limit: usize) -> Option<(usize, usize)> {
    let manifest = read_json(&reference.join("manifest.json"));
    let (low, high) = (
        corner(&manifest, "blend_chunk_min"),
        corner(&manifest, "blend_chunk_max"),
    );
    // Opening a world writes its lock, so it opens a copy.
    let dir = tempfile::tempdir().unwrap();
    let world = dir.path().join("world");
    crate::support::copy_tree(&reference.join("blend_input"), &world);
    let storage = Arc::new(AnvilStorage::new(case.codec.clone()));
    storage
        .open(case.name, world.to_str().unwrap(), &overworld())
        .unwrap();
    let old: BTreeSet<(i32, i32)> = storage
        .chunks(case.name)
        .unwrap()
        .into_iter()
        .map(|pos| (pos.x, pos.z))
        .collect();
    let has_blending_data = |&(x, z): &(i32, i32)| {
        let found = storage.old_chunk(case.name, ChunkPos { x, z });
        found.unwrap().is_some()
    };
    if !old.iter().any(has_blending_data) {
        return None;
    }
    case.blend(SEED, storage);
    let mut blended = WorldFolder::new(reference.join("blended"))
        .dimension(case.stem.dimension_type, false)
        .unwrap();
    // The new chunks, those nearest to the old ones first, where blending matters most.
    let mut new: Vec<(i32, i32)> = (low..=high)
        .flat_map(|x| (low..=high).map(move |z| (x, z)))
        .filter(|at| !old.contains(at))
        .collect();
    new.sort_by_key(|&(x, z)| {
        let near = |(ox, oz): &(i32, i32)| (x - ox).pow(2) + (z - oz).pow(2);
        (old.iter().map(near).min(), x, z)
    });
    let (mut blocks, mut biomes) = (0, 0);
    let step = (new.len() / limit.min(new.len())).max(1);
    for &(x, z) in new.iter().step_by(step) {
        let nbt = blended.read_nbt(x, z).unwrap().unwrap();
        let want = case.codec.decode(&nbt).unwrap();
        let got = case.generate(SEED, x, z);
        let (wrong, _) = case.block_differences(&want, got.pos, |[x, y, z]| got.block(x, y, z));
        let cells = case.biome_differences(&want, &got);
        if let Some(&[bx, y, bz]) = wrong.first() {
            eprintln!(
                "chunk ({x}, {z}): {} blocks differ, first at {bx} {y} {bz}: {} (mine) vs {}",
                wrong.len(),
                case.name_of(got.block(bx, y, bz).unwrap()),
                case.name_of(want.block(bx, y, bz).unwrap()),
            );
        }
        if cells > 0 {
            eprintln!("chunk ({x}, {z}): {cells} biome cells differ");
        }
        blocks += wrong.len();
        biomes += cells;
    }
    Some((blocks, biomes))
}

#[test]
fn terrain_next_to_an_upgraded_world_matches_vanillas() {
    let Some(dir) = parity::vanilla_dir() else {
        eprintln!("skipped: no data/vanilla (run `cargo xtask extract-data`)");
        return;
    };
    // A debug build takes long for every chunk. `OREWYN_PARITY_ALL=1` with `--release`
    // compares them all.
    let limit = if std::env::var_os("OREWYN_PARITY_ALL").is_some() {
        usize::MAX
    } else {
        12
    };
    for reference in recordings::upgrades() {
        if !reference.join("blended").is_dir() {
            recordings::skip(&format!(
                "{}: no blended chunks (record it again with `cargo xtask reference-upgrades \
                 --accept-eula`)",
                reference.display()
            ));
            continue;
        }
        let case = parity::case(&dir, Stem::OVERWORLD, "terrain");
        let Some((blocks, biomes)) = compare(&case, &reference, limit) else {
            eprintln!("{}: no old chunks, nothing to blend", reference.display());
            continue;
        };
        eprintln!(
            "{}: {blocks} blocks and {biomes} biome cells differ",
            reference.display()
        );
        assert_eq!((blocks, biomes), (0, 0), "{}", reference.display());
    }
}
