//! The blocks of structures against the chunks the vanilla server wrote with structures
//! (`cargo xtask reference-chunks --set structures`): every block and block entity inside the box
//! of a piece, in a world decorated in the order that vanilla recorded. Without a recording the
//! test says so and passes. `OREWYN_PARITY_ALL=1` compares every chunk with such a piece, which
//! needs `--release`; the default takes the first four of each structure and seed.
#![allow(
    missing_docs,
    clippy::unwrap_used,
    clippy::cast_possible_truncation,
    reason = "a test file"
)]

use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;

use orewyn_storage::anvil::WorldFolder;
use orewyn_vanilla::worldgen::features::FeatureWorld;
use orewyn_vanilla::worldgen::stem::Stem;
use orewyn_vanilla::worldgen::structure::{BBox, Catalog, WorldStructures};

use crate::parity::{Case, case, read_json, vanilla_dir};
use crate::replay::{Plan, Pos, order, pair};
use crate::structure_blocks::{Tally, compare, compare_entities};

/// How far under a mansion piece the comparison looks, where its cobblestone foundation is.
const FOUNDATION: i32 = 8;

/// The boxes of the pieces that reach the chunk, of the structures whose ID starts with one of
/// `kinds`.
fn piece_boxes(
    structures: &WorldStructures,
    world: &FeatureWorld,
    chunk: Pos,
    kinds: &[&str],
) -> Vec<BBox> {
    let near = structures.references(world.terrain(), chunk).unwrap();
    near.iter()
        .filter(|s| {
            let id = &structures.catalog().structures[s.structure].id;
            kinds.iter().any(|kind| id.starts_with(kind))
        })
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

/// Replays the recording up to the first `limit` chunks of each group of kinds.
fn compare_seed(
    case: &Case,
    dir: &Path,
    catalog: &Arc<Catalog>,
    recording: &Path,
    (groups, limit): (&[&[&str]], usize),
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
    let targets: Vec<Pos> = manifest["targets"]
        .as_array()
        .unwrap()
        .iter()
        .map(pair)
        .collect();
    for &kinds in groups {
        let mine: Vec<Pos> = targets
            .iter()
            .copied()
            .filter(|&at| !piece_boxes(&structures, &world, at, kinds).is_empty())
            .take(limit)
            .collect();
        assert!(
            !mine.is_empty(),
            "the recording of seed {seed} holds none of {kinds:?}: record it again"
        );
        let plan = Plan::new(&order(&file, case.stem.dimension_type), &mine);
        let mut world = FeatureWorld::for_stem(dir, case.stem, seed).unwrap();
        world.set_structures(Rc::clone(&structures));
        world.remember_placements();
        let mut regions = WorldFolder::new(recording)
            .dimension(case.stem.dimension_type, false)
            .unwrap();
        plan.run(&mut world, |world, (x, z)| {
            let nbt = regions.read_nbt(x, z).unwrap().unwrap();
            let want = case.codec.decode(&nbt).unwrap();
            let boxes = piece_boxes(&structures, world, (x, z), kinds);
            compare(case, world, &want, (x, z), &boxes, tally);
            compare_entities(world, &want, &boxes, tally);
        });
    }
}

/// Compares the structures of `groups` in the recordings of a dimension.
fn check(stem: Stem, groups: &[&[&str]]) {
    let Some(dir) = vanilla_dir() else {
        eprintln!("skipped: no data/vanilla (run `cargo xtask extract-data`)");
        return;
    };
    let case = case(&dir, stem, "structures");
    let seeds = case.recorded_seeds();
    if seeds.is_empty() {
        return;
    }
    let limit = std::env::var("OREWYN_PARITY_LIMIT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or_else(|| {
            if std::env::var_os("OREWYN_PARITY_ALL").is_some() {
                usize::MAX
            } else {
                4
            }
        });
    let catalog = Arc::new(Catalog::load(&dir).unwrap());
    let mut tally = Tally::default();
    for seed in &seeds {
        compare_seed(&case, &dir, &catalog, seed, (groups, limit), &mut tally);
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
    assert!(tally.chunks > 0, "no structure chunk was compared");
    assert_eq!(wrong, 0);
    assert!(tally.wrong_entities.is_empty());
}

#[test]
fn overworld_structures_match_the_reference_chunks() {
    check(
        Stem::OVERWORLD,
        &[
            &[
                "minecraft:village_",
                "minecraft:stronghold",
                "minecraft:mineshaft",
            ],
            &["minecraft:pillager_outpost"],
            &["minecraft:ancient_city"],
            &["minecraft:trail_ruins"],
            &["minecraft:trial_chambers"],
            &["minecraft:abandoned_camp_"],
            &["minecraft:mansion"],
            &["minecraft:monument"],
            &["minecraft:ocean_ruin_"],
            &["minecraft:shipwreck"],
            &["minecraft:buried_treasure"],
        ],
    );
}

#[test]
fn end_structures_match_the_reference_chunks() {
    check(Stem::END, &[&["minecraft:end_city"]]);
}

#[test]
fn nether_structures_match_the_reference_chunks() {
    check(
        Stem::NETHER,
        &[
            &["minecraft:fortress"],
            &["minecraft:bastion_remnant"],
            &["minecraft:nether_fossil"],
        ],
    );
}
