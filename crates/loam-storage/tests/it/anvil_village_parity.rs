//! The blocks of villages, strongholds, mineshafts, woodland mansions and end cities against the
//! chunks the vanilla server wrote with structures (`cargo xtask reference-chunks --set
//! structures`): every block and block entity inside the box of their pieces, in a world decorated
//! in the order that vanilla recorded. Without a recording the test says so and passes.
//! `LOAM_PARITY_ALL=1` compares every such chunk, which needs `--release`; the default takes the
//! first four of each seed.
#![allow(
    missing_docs,
    clippy::unwrap_used,
    clippy::cast_possible_truncation,
    reason = "a test file"
)]

use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;

use loam_storage::anvil::WorldFolder;
use loam_vanilla::worldgen::features::FeatureWorld;
use loam_vanilla::worldgen::stem::Stem;
use loam_vanilla::worldgen::structure::{BBox, Catalog, WorldStructures};

use crate::parity::{Case, case, read_json, vanilla_dir};
use crate::replay::{Plan, Pos, order, pair};
use crate::structure_compare::{Tally, compare, compare_entities};

/// How far under a mansion piece the comparison looks, where its cobblestone foundation is.
const FOUNDATION: i32 = 8;

/// Which structures of a dimension have their blocks compared.
type Compared = fn(&str) -> bool;

/// The overworld structures that Loam builds.
fn overworld(id: &str) -> bool {
    id.starts_with("minecraft:village_")
        || matches!(
            id,
            "minecraft:stronghold"
                | "minecraft:mineshaft"
                | "minecraft:mineshaft_mesa"
                | "minecraft:mansion"
        )
}

/// The End structures that Loam builds.
fn end(id: &str) -> bool {
    id == "minecraft:end_city"
}

/// The boxes of the compared pieces that reach the chunk.
fn village_boxes(
    structures: &WorldStructures,
    world: &FeatureWorld,
    compared: Compared,
    chunk: Pos,
) -> Vec<BBox> {
    let near = structures.references(world.terrain(), chunk).unwrap();
    near.iter()
        .filter(|s| compared(&structures.catalog().structures[s.structure].id))
        .flat_map(|s| {
            let mansion = structures.catalog().structures[s.structure].id == "minecraft:mansion";
            let under = if mansion { FOUNDATION } else { 0 };
            s.piece_boxes().map(move |mut b| {
                b.min[1] -= under;
                b
            })
        })
        .filter(|b| b.meets_chunk(chunk.0, chunk.1, 0))
        .collect()
}

/// Replays the recording up to its first `limit` village chunks.
fn compare_seed(
    case: &Case,
    dir: &Path,
    (catalog, compared): (&Arc<Catalog>, Compared),
    recording: &Path,
    limit: usize,
    tally: &mut Tally,
) {
    let manifest = read_json(&recording.join("manifest.json"));
    let Ok(file) = std::fs::read_to_string(recording.join("order.txt")) else {
        case.missing("the recording has no order.txt: it is older than the replay");
        return;
    };
    let structures = Rc::new(WorldStructures::new(Arc::clone(catalog)));
    let seed = manifest["seed"].as_i64().unwrap();
    let mut world = FeatureWorld::for_stem(dir, case.stem, seed).unwrap();
    world.set_structures(Rc::clone(&structures));
    world.remember_placements();
    let targets: Vec<Pos> = manifest["targets"]
        .as_array()
        .unwrap()
        .iter()
        .map(pair)
        .filter(|&at| !village_boxes(&structures, &world, compared, at).is_empty())
        .take(limit)
        .collect();
    let plan = Plan::new(&order(&file, case.stem.dimension_type), &targets);
    let mut regions = WorldFolder::new(recording)
        .dimension(case.stem.dimension_type, false)
        .unwrap();
    plan.run(&mut world, |world, (x, z)| {
        let nbt = regions.read_nbt(x, z).unwrap().unwrap();
        let want = case.codec.decode(&nbt).unwrap();
        let boxes = village_boxes(&structures, world, compared, (x, z));
        compare(case, world, &want, (x, z), &boxes, tally);
        compare_entities(world, &want, &boxes, tally);
    });
}

/// Compares the pieces of one dimension's recordings.
fn compare_pieces(stem: Stem, compared: Compared) {
    let Some(dir) = vanilla_dir() else {
        eprintln!("skipped: no data/vanilla (run `cargo xtask extract-data`)");
        return;
    };
    let case = case(&dir, stem, "structures");
    let seeds = case.recorded_seeds();
    if seeds.is_empty() {
        return;
    }
    let limit = std::env::var("LOAM_PARITY_LIMIT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or_else(|| {
            if std::env::var_os("LOAM_PARITY_ALL").is_some() {
                usize::MAX
            } else {
                4
            }
        });
    let catalog = Arc::new(Catalog::load(&dir).unwrap());
    let mut tally = Tally::default();
    for seed in &seeds {
        compare_seed(&case, &dir, (&catalog, compared), seed, limit, &mut tally);
    }
    let mut top: Vec<_> = tally.kinds.iter().collect();
    top.sort_by_key(|(_, n)| std::cmp::Reverse(**n));
    for ((mine, theirs), n) in top.iter().take(25) {
        eprintln!("{n:7} {mine} (mine) vs {theirs} (vanilla)");
    }
    let wrong: usize = tally.kinds.values().sum();
    for line in tally.wrong_entities.iter().take(20) {
        eprintln!("{line}");
    }
    eprintln!(
        "{} structure chunks, {} blocks compared, {wrong} differ, {} plants lost their support; {} block entities, {} differ",
        tally.chunks,
        tally.blocks,
        tally.unsupported_plants,
        tally.entities,
        tally.wrong_entities.len()
    );
    assert!(
        tally.chunks > 0,
        "the recording holds no structure: record it again"
    );
    assert_eq!(wrong, 0);
    assert!(tally.wrong_entities.is_empty());
}

#[test]
fn structure_pieces_match_the_reference_chunks() {
    compare_pieces(Stem::OVERWORLD, overworld);
}

#[test]
fn end_cities_match_the_reference_chunks() {
    compare_pieces(Stem::END, end);
}
