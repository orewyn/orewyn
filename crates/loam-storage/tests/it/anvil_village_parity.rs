//! The blocks of villages, woodland mansions and end cities against the chunks the vanilla server wrote with structures
//! (`cargo xtask reference-chunks --set structures`): every block and block entity inside the box
//! of a piece of theirs, in a world decorated in the order that vanilla recorded. Without a recording the test
//! says so and passes. `LOAM_PARITY_ALL=1` compares every village chunk, which needs
//! `--release`; the default takes the first four of each seed and kind.
#![allow(
    missing_docs,
    clippy::unwrap_used,
    clippy::cast_possible_truncation,
    reason = "a test file"
)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;

use loam_storage::anvil::{WorldFolder, block_entity_nbt};
use loam_vanilla::worldgen::features::FeatureWorld;
use loam_vanilla::worldgen::stem::Stem;
use loam_vanilla::worldgen::structure::{BBox, Catalog, WorldStructures};

use crate::anvil_block_entity_parity::entity;
use crate::parity::{Case, case, read_json, vanilla_dir};
use crate::replay::{Plan, Pos, order, pair};

/// Plants that a feature put on ground which a later decoration replaced. Vanilla removes them
/// in the post-processing of the chunk, which `FeatureWorld` does not run.
///
/// ponytail: upgrade path: run the post-processing marks in `FeatureWorld` and drop this.
fn lost_support(mine: &str, theirs: &str, below: &str) -> bool {
    theirs == "minecraft:air"
        && matches!(mine, "minecraft:short_grass" | "minecraft:azure_bluet")
        && matches!(
            below,
            "minecraft:sand" | "minecraft:gravel" | "minecraft:dirt_path"
        )
}

#[derive(Default)]
struct Tally {
    chunks: usize,
    blocks: usize,
    unsupported_plants: usize,
    entities: usize,
    wrong_entities: Vec<String>,
    /// How often each pair of (generated, recorded) block names differs.
    kinds: BTreeMap<(String, String), usize>,
}

/// The structures whose ID starts with one of the prefixes.
type Kinds = &'static [&'static str];

/// How far under a mansion piece the comparison looks, where its cobblestone foundation is.
const FOUNDATION: i32 = 8;

/// The boxes of the pieces of `kinds` that reach the chunk.
fn boxes_of(
    structures: &WorldStructures,
    world: &FeatureWorld,
    kinds: Kinds,
    chunk: Pos,
) -> Vec<BBox> {
    let near = structures.references(world.terrain(), chunk).unwrap();
    near.iter()
        .filter(|s| {
            let id = &structures.catalog().structures[s.structure].id;
            kinds.iter().any(|kind| id.starts_with(kind))
        })
        .flat_map(|s| {
            let mut boxes: Vec<BBox> = s.piece_boxes().collect();
            if structures.catalog().structures[s.structure].id == "minecraft:mansion" {
                for b in &mut boxes {
                    b.min[1] -= FOUNDATION;
                }
            }
            boxes
        })
        .filter(|b| b.meets_chunk(chunk.0, chunk.1, 0))
        .collect()
}

/// Compares the blocks of `boxes` that lie in `chunk`.
fn compare(
    case: &Case,
    world: &FeatureWorld,
    want: &loam_world::Chunk,
    (x, z): Pos,
    boxes: &[BBox],
    tally: &mut Tally,
) {
    tally.chunks += 1;
    for b in boxes {
        for by in b.min[1]..=b.max[1] {
            for bz in b.min[2].max(z * 16)..=b.max[2].min(z * 16 + 15) {
                for bx in b.min[0].max(x * 16)..=b.max[0].min(x * 16 + 15) {
                    tally.blocks += 1;
                    let mine = case.name_of(world.state(bx, by, bz));
                    let theirs = case.name_of(want.block(bx, by, bz).unwrap());
                    if mine != theirs {
                        let below = case.name_of(world.state(bx, by - 1, bz));
                        if lost_support(mine, theirs, below) {
                            tally.unsupported_plants += 1;
                            continue;
                        }
                        let kind = (mine.to_owned(), theirs.to_owned());
                        *tally.kinds.entry(kind).or_default() += 1;
                    }
                }
            }
        }
    }
}

/// Compares the block entities of `boxes` that lie in the chunk.
fn compare_entities(
    world: &FeatureWorld,
    want: &loam_world::Chunk,
    boxes: &[BBox],
    tally: &mut Tally,
) {
    let inside = |[x, y, z]: [i32; 3]| {
        boxes.iter().any(|b| {
            (b.min[0]..=b.max[0]).contains(&x)
                && (b.min[1]..=b.max[1]).contains(&y)
                && (b.min[2]..=b.max[2]).contains(&z)
        })
    };
    let data = world.region().chunk((want.pos.x, want.pos.z)).unwrap();
    let mine: BTreeMap<_, _> = data
        .block_entities()
        .filter(|&(pos, _)| inside(pos))
        .map(|(pos, data)| (pos, entity(&block_entity_nbt(data))))
        .collect();
    let theirs: BTreeMap<_, _> = want
        .block_entities
        .values()
        .map(|e| ([e.pos.x, e.pos.y, e.pos.z], entity(&e.nbt)))
        .filter(|&(pos, _)| inside(pos))
        .collect();
    tally.entities += theirs.len();
    let positions: BTreeSet<_> = mine.keys().chain(theirs.keys()).collect();
    for pos in positions {
        let (got, want) = (mine.get(pos), theirs.get(pos));
        if got != want {
            tally
                .wrong_entities
                .push(format!("{pos:?}: mine {got:?} want {want:?}"));
        }
    }
}

/// Replays the recording up to its first `limit` village chunks.
fn compare_seed(
    case: &Case,
    dir: &Path,
    (catalog, kinds): (&Arc<Catalog>, Kinds),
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
    let targets: Vec<Pos> = manifest["targets"]
        .as_array()
        .unwrap()
        .iter()
        .map(pair)
        .filter(|&at| !boxes_of(&structures, &world, kinds, at).is_empty())
        .take(limit)
        .collect();
    let plan = Plan::new(&order(&file, case.stem.dimension_type), &targets);
    let mut regions = WorldFolder::new(recording)
        .dimension(case.stem.dimension_type, false)
        .unwrap();
    plan.run(&mut world, |world, (x, z)| {
        let nbt = regions.read_nbt(x, z).unwrap().unwrap();
        let want = case.codec.decode(&nbt).unwrap();
        let boxes = boxes_of(&structures, world, kinds, (x, z));
        compare(case, world, &want, (x, z), &boxes, tally);
        compare_entities(world, &want, &boxes, tally);
    });
}

/// Compares the pieces of `kinds` in the recordings of one dimension.
fn compare_kinds(stem: Stem, kinds: Kinds) {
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
        compare_seed(&case, &dir, (&catalog, kinds), seed, limit, &mut tally);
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
        "{} chunks of {kinds:?}, {} blocks compared, {wrong} differ, {} plants lost their support; {} block entities, {} differ",
        tally.chunks,
        tally.blocks,
        tally.unsupported_plants,
        tally.entities,
        tally.wrong_entities.len()
    );
    assert!(
        tally.chunks > 0,
        "the recording holds no {kinds:?}: record it again"
    );
    assert_eq!(wrong, 0);
    assert!(tally.wrong_entities.is_empty());
}

#[test]
fn villages_match_the_reference_chunks() {
    compare_kinds(Stem::OVERWORLD, &["minecraft:village_"]);
}

#[test]
fn woodland_mansions_match_the_reference_chunks() {
    compare_kinds(Stem::OVERWORLD, &["minecraft:mansion"]);
}

#[test]
fn end_cities_match_the_reference_chunks() {
    compare_kinds(Stem::END, &["minecraft:end_city"]);
}
