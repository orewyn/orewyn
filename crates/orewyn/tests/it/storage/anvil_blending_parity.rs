//! New terrain next to an upgraded world against what the vanilla server generated there with
//! empty feature lists (`cargo xtask reference-upgrades`): every block and biome of the chunks
//! within reach of the old ones, the terrain that half-made old chunks keep, and the surface
//! heights that the old chunks are saved with. Without a recording the test says so and passes, unless
//! `OREWYN_PARITY_REQUIRE` is set.
#![allow(clippy::unwrap_used, reason = "a test file")]

use orewyn::model::world_storage::WorldStorage;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use orewyn::storage::anvil::{AnvilStorage, Regions, WorldFolder};
use orewyn::vanilla::worldgen::stem::Stem;
use orewyn::wire::{Nbt, NbtCompound};
use orewyn_shared::world::provider::{OldChunk, OldChunks};
use orewyn_shared::world::{Chunk, ChunkPos, Status};

use crate::common::recordings;
use crate::storage::anvil_storage::overworld;
use crate::storage::parity::{self, Case, read_json};

/// The seed of every upgrade recording.
const SEED: i64 = 12_345;

fn corner(manifest: &serde_json::Value, key: &str) -> i32 {
    i32::try_from(manifest[key][0].as_i64().unwrap()).unwrap()
}

/// The surface heights in the `blending_data` of a chunk, if it saved any.
fn heights(nbt: &NbtCompound) -> Option<Vec<f32>> {
    let data = nbt.get("blending_data").and_then(Nbt::as_compound)?;
    let Some(Nbt::List(list)) = data.get("heights") else {
        return None;
    };
    let float = |item: &Nbt| match item {
        Nbt::Float(v) => *v,
        other => panic!("a height that is no float: {other:?}"),
    };
    Some(list.items().iter().map(float).collect())
}

/// What differs from vanilla around the old chunks.
#[derive(Debug, Default, PartialEq)]
struct Differences {
    blocks: usize,
    biomes: usize,
    /// Blocks of half-made old chunks, which vanilla keeps.
    kept: usize,
    /// Surface heights of old chunks.
    heights: usize,
}

/// What differs over the chunks around the old ones; `None` when no stored chunk is old, so
/// there is nothing to blend with.
fn compare(case: &Case, reference: &Path, limit: usize) -> Option<Differences> {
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
    let old: BTreeMap<(i32, i32), OldChunk> = storage
        .chunks(case.name)
        .unwrap()
        .into_iter()
        .filter_map(|pos| {
            let found = storage.old_chunk(case.name, pos).unwrap()?;
            Some(((pos.x, pos.z), found))
        })
        .collect();
    if old.is_empty() {
        return None;
    }
    case.blend(SEED, Arc::<AnvilStorage>::clone(&storage));
    let mut blended = WorldFolder::new(reference.join("blended"))
        .dimension(case.stem.dimension_type, false)
        .unwrap();
    // The new chunks, those nearest to the old ones first, where blending matters most.
    let mut new: Vec<(i32, i32)> = (low..=high)
        .flat_map(|x| (low..=high).map(move |z| (x, z)))
        .filter(|at| !old.contains_key(at))
        .collect();
    new.sort_by_key(|&(x, z)| {
        let near = |(ox, oz): &(i32, i32)| (x - ox).pow(2) + (z - oz).pow(2);
        (old.keys().map(near).min(), x, z)
    });
    let mut found = Differences::default();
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
        found.blocks += wrong.len();
        found.biomes += cells;
    }
    for (&(x, z), chunk) in &old {
        if chunk.chunk.status >= Status::Features || x < low || x > high || z < low || z > high {
            continue;
        }
        let nbt = blended.read_nbt(x, z).unwrap().unwrap();
        let want = case.codec.decode(&nbt).unwrap();
        let kept = &chunk.chunk;
        let (wrong, _) = case.block_differences(&want, kept.pos, |[x, y, z]| kept.block(x, y, z));
        found.kept += wrong.len();
    }
    found.heights = height_differences(case, &storage, &old, &mut blended);
    Some(found)
}

/// Saves the old chunks, and compares the heights that they are saved with against those
/// that vanilla saved.
fn height_differences(
    case: &Case,
    storage: &AnvilStorage,
    old: &BTreeMap<(i32, i32), OldChunk>,
    blended: &mut Regions,
) -> usize {
    let chunks: Vec<Chunk> = old.values().map(|o| o.chunk.clone()).collect();
    storage.save(case.name, &chunks).unwrap();
    let (mut compared, mut wrong) = (0, 0);
    for &(x, z) in old.keys() {
        let saved = storage.old_chunk(case.name, ChunkPos { x, z }).unwrap();
        let Some(mine) = saved.and_then(|o| o.heights) else {
            continue;
        };
        let vanilla = blended.read_nbt(x, z).unwrap().and_then(|n| heights(&n));
        let Some(vanilla) = vanilla else {
            continue;
        };
        for (mine, vanilla) in mine.iter().zip(&vanilla) {
            if *mine < f32::MAX && *vanilla < f32::MAX {
                compared += 1;
                if (mine - vanilla).abs() > f32::EPSILON {
                    eprintln!("chunk ({x}, {z}): height {mine} (mine) vs {vanilla}");
                    wrong += 1;
                }
            }
        }
    }
    assert!(compared > 0, "no saved height to compare");
    wrong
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
        let Some(found) = compare(&case, &reference, limit) else {
            eprintln!("{}: no old chunks, nothing to blend", reference.display());
            continue;
        };
        eprintln!("{}: {found:?}", reference.display());
        assert_eq!(found, Differences::default(), "{}", reference.display());
    }
}
