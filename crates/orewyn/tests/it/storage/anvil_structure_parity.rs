//! The structure parity check: the structure starts and references that `WorldStructures`
//! computes against those in the chunks that the vanilla server wrote with
//! `generate-structures=true` (`cargo xtask reference-chunks --set structures`, with
//! `--dimension nether` or `end`). Without a recording of a dimension the test says so and
//! passes.
//!
//! Every stored chunk near a target is compared, whatever its status. `OREWYN_PARITY_ALL=1`
//! compares them all, which needs `--release`; the default takes about a hundred of each
//! seed, spread over the set. `OREWYN_PARITY_DIMENSION` picks one of `overworld`, `nether` and `end`.
#![allow(
    missing_docs,
    clippy::unwrap_used,
    clippy::cast_possible_truncation,
    clippy::too_many_lines,
    reason = "a test file"
)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::storage::common::recordings;
use crate::storage::structure_nbt::{mine, same_saved_starts, vanilla_references, vanilla_starts};
use orewyn::protocol::Nbt;
use orewyn::storage::anvil::WorldFolder;
use orewyn::vanilla::worldgen::stem::Stem;
use orewyn::vanilla::worldgen::structure::{Catalog, WorldStructures};
use orewyn::vanilla::worldgen::terrain::TerrainGenerator;

/// How far around a target chunk the recording holds chunks that have starts.
const MARGIN: i32 = 10;

/// The dimensions: the name, the stem, the world folder's dimension and the folder under
/// `reference/`.
const DIMENSIONS: [(&str, Stem, &str, &str); 3] = [
    (
        "overworld",
        Stem::OVERWORLD,
        "minecraft:overworld",
        "structures",
    ),
    (
        "nether",
        Stem::NETHER,
        "minecraft:the_nether",
        "the_nether/structures",
    ),
    ("end", Stem::END, "minecraft:the_end", "the_end/structures"),
];

/// What the comparison saw.
#[derive(Default)]
struct Totals {
    chunks: usize,
    saved: usize,
    referenced: usize,
    found: BTreeMap<String, usize>,
    wrong: Vec<String>,
}

fn vanilla_dir() -> Option<PathBuf> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla");
    let mut versions: Vec<_> = std::fs::read_dir(root).ok()?.flatten().collect();
    versions.sort_by_key(std::fs::DirEntry::file_name);
    versions
        .into_iter()
        .map(|e| e.path())
        .find(|p| p.join("data/minecraft/worldgen/structure_set").exists())
}

/// The chunks of one recorded seed, compared.
fn compare(
    (dir, catalog): (&Path, &Arc<Catalog>),
    (name, stem, id, _): (&str, Stem, &str, &str),
    seed_dir: &Path,
    totals: &mut Totals,
) {
    // The types whose piece boxes are compared.
    let laid_out: BTreeSet<String> = catalog
        .structures
        .iter()
        .filter(|s| {
            [
                "jigsaw",
                "mineshaft",
                "stronghold",
                "fortress",
                "nether_fossil",
                "woodland_mansion",
                "end_city",
                "ruined_portal",
                "ocean_monument",
                "ocean_ruin",
                "shipwreck",
                "buried_treasure",
            ]
            .contains(&&*s.kind)
        })
        .map(|s| s.id.clone())
        .collect();
    let limit = if std::env::var_os("OREWYN_PARITY_ALL").is_some() {
        usize::MAX
    } else {
        100
    };
    let manifest: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(seed_dir.join("manifest.json")).unwrap())
            .unwrap();
    let seed = manifest["seed"].as_i64().unwrap();
    let preset = WorldFolder::new(seed_dir).read_preset().unwrap();
    let preset = preset.unwrap_or_default();
    let terrain = TerrainGenerator::for_preset(dir, stem, seed, &preset).unwrap();
    let structures = WorldStructures::new(Arc::clone(catalog));
    let mut regions = WorldFolder::new(seed_dir).dimension(id, false).unwrap();
    let mut near = BTreeSet::new();
    for target in manifest["targets"].as_array().unwrap() {
        let at = |i: usize| target[i].as_i64().unwrap() as i32;
        for dx in -MARGIN..=MARGIN {
            for dz in -MARGIN..=MARGIN {
                near.insert((at(0) + dx, at(1) + dz));
            }
        }
    }
    // The sample spreads over the whole set, whose first chunks by position are far single
    // ones without structures, and over the targets, among which the recorded structures are.
    let stride = (near.len() / limit).max(1);
    let mut sample: BTreeSet<(i32, i32)> = near.iter().copied().step_by(stride).collect();
    let targets = manifest["targets"].as_array().unwrap();
    let stride = (targets.len() / limit).max(1);
    for (i, target) in targets.iter().enumerate() {
        let at = |i: usize| target[i].as_i64().unwrap() as i32;
        // A small structure reaches too few chunks for the stride to hit: take its start.
        let starts = structures.starts(&terrain, (at(0), at(1))).unwrap();
        let has_start = starts.iter().any(|s| s.bounding_box(catalog).is_some());
        if i % stride == 0 || has_start {
            sample.insert((at(0), at(1)));
        }
    }
    let mut compared = 0;
    for &(x, z) in &sample {
        let Some(nbt) = regions.read_nbt(x, z).unwrap() else {
            continue;
        };
        compared += 1;
        let want = vanilla_starts(&nbt, &laid_out);
        let own = structures.starts(&terrain, (x, z)).unwrap();
        let got = mine(&structures, &own, &laid_out);
        for id in want.keys() {
            *totals.found.entry(id.clone()).or_default() += 1;
        }
        if want != got {
            totals.wrong.push(format!(
                "{name} seed {seed} chunk ({x}, {z}): {want:?} != {got:?}"
            ));
        }
        // A piece that settles on the ground saves where a decorated world put it: the block
        // parity compares those.
        let fixed: Vec<_> = own
            .iter()
            .filter(|s| laid_out.contains(&structures.catalog().structures[s.structure].id))
            .cloned()
            .collect();
        totals.saved +=
            same_saved_starts(&structures, &fixed, &nbt, (seed, x, z), &mut totals.wrong);
        // References exist from `structure_references` on; vanilla fills them for every
        // chunk at least at `biomes`.
        let status = nbt.get("status").and_then(Nbt::as_str).unwrap_or_default();
        if status == "minecraft:structure_starts" {
            continue;
        }
        let reached = structures.references(&terrain, (x, z)).unwrap();
        for id in &laid_out {
            let got: BTreeSet<(i32, i32)> = reached
                .iter()
                .filter(|s| &structures.catalog().structures[s.structure].id == id)
                .map(|s| s.chunk)
                .collect();
            let want = vanilla_references(&nbt, id);
            totals.referenced += want.len();
            if want != got {
                totals.wrong.push(format!(
                    "{name} seed {seed} chunk ({x}, {z}) references of {id}: {want:?} != {got:?}"
                ));
            }
        }
    }
    totals.chunks += compared;
}

#[test]
fn structures_match_the_reference_chunks() {
    let Some(dir) = vanilla_dir() else {
        eprintln!("skipped: no data/vanilla (run `cargo xtask extract-data`)");
        return;
    };
    let only = std::env::var("OREWYN_PARITY_DIMENSION").ok();
    let catalog = Arc::new(Catalog::load(&dir).unwrap());
    let mut totals = Totals::default();
    for dimension in DIMENSIONS {
        let (name, _, _, reference) = dimension;
        if only.as_deref().is_some_and(|o| o != name) {
            continue;
        }
        let Ok(seeds) = std::fs::read_dir(dir.join("reference").join(reference)) else {
            recordings::skip(&format!(
                "no {name} structures reference (run `cargo xtask reference-chunks --accept-eula --set structures --dimension {name}`)"
            ));
            continue;
        };
        for seed_dir in seeds.flatten() {
            let before = totals.referenced;
            compare((&dir, &catalog), dimension, &seed_dir.path(), &mut totals);
            assert!(
                totals.referenced > before,
                "{} holds no structure: record it again",
                seed_dir.path().display()
            );
        }
    }
    let Totals {
        chunks,
        saved,
        referenced,
        found,
        wrong,
    } = totals;
    eprintln!(
        "{chunks} chunks compared, {saved} saved starts, {referenced} references, starts: {found:?}"
    );
    assert!(
        wrong.is_empty(),
        "{} differences:\n{}",
        wrong.len(),
        wrong[..wrong.len().min(20)].join("\n")
    );
}

/// Vanilla's flat world starts only its own structure sets, on the heights of its layers.
#[test]
fn flat_world_structures_match_the_reference_chunks() {
    let Some(dir) = vanilla_dir() else {
        eprintln!("skipped: no data/vanilla (run `cargo xtask extract-data`)");
        return;
    };
    let Ok(seeds) = std::fs::read_dir(dir.join("reference/preset_flat/structures")) else {
        recordings::skip(
            "no flat structures reference (run `cargo xtask reference-chunks --accept-eula --set structures --preset flat`)",
        );
        return;
    };
    let catalog = Arc::new(Catalog::load(&dir).unwrap());
    let mut totals = Totals::default();
    for seed_dir in seeds.flatten() {
        compare(
            (&dir, &catalog),
            DIMENSIONS[0],
            &seed_dir.path(),
            &mut totals,
        );
    }
    assert!(totals.referenced > 0, "the recording holds no structure");
    assert_eq!(totals.wrong, Vec::<String>::new());
}
