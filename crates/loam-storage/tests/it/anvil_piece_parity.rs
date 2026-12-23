//! The blocks of structure pieces against the chunks the vanilla server wrote with structures
//! (`cargo xtask reference-chunks --set structures`): every block and block entity inside the box
//! of a piece, in a world decorated in the order that vanilla recorded. Without a recording the test
//! says so and passes. `LOAM_PARITY_ALL=1` compares every such chunk, which needs
//! `--release`; the default takes the first four of each family of structures and seed.
#![allow(
    missing_docs,
    clippy::unwrap_used,
    clippy::cast_possible_truncation,
    reason = "a test file"
)]

mod allowances;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;

use loam_storage::anvil::{WorldFolder, block_entity_nbt};
use loam_vanilla::worldgen::features::FeatureWorld;
use loam_vanilla::worldgen::structure::{BBox, Catalog, WorldStructures};
use loam_world::ChunkPos;

use self::allowances::{berg_hole, lost_support, unticked};
use crate::anvil_block_entity_parity::entity;
use crate::parity::{Case, case, read_json, vanilla_dir};
use crate::replay::{Plan, Pos, order, pair};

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

/// The structures whose pieces place their blocks, by the start of their ID.
const FAMILIES: [&str; 7] = [
    "minecraft:village_",
    "minecraft:stronghold",
    "minecraft:mineshaft",
    "minecraft:monument",
    "minecraft:ocean_ruin_",
    "minecraft:shipwreck",
    "minecraft:buried_treasure",
];

/// The boxes of the pieces of `families` that reach the chunk.
fn piece_boxes(
    structures: &WorldStructures,
    world: &FeatureWorld,
    chunk: Pos,
    families: &[&str],
) -> Vec<BBox> {
    let near = structures.references(world.terrain(), chunk).unwrap();
    near.iter()
        .filter(|s| {
            let id = &structures.catalog().structures[s.structure].id;
            families.iter().any(|family| id.starts_with(family))
        })
        .flat_map(|s| s.piece_boxes().collect::<Vec<_>>())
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
    let inside = |at: [i32; 3]| boxes.iter().any(|b| within(b, at));
    tally.blocks += blocks_in(boxes, (x, z));
    // Vanilla ticks fluids and magma after generation, which the shared comparison excuses.
    let (differ, _) = case.block_differences(want, ChunkPos { x, z }, |[x, y, z]| {
        Some(world.state(x, y, z))
    });
    for [bx, by, bz] in differ.into_iter().filter(|&at| inside(at)) {
        let mine = case.name_of(world.state(bx, by, bz));
        let theirs = case.name_of(want.block(bx, by, bz).unwrap());
        let below = case.name_of(world.state(bx, by - 1, bz));
        if mine == theirs {
            continue;
        }
        if lost_support(mine, theirs, below) {
            tally.unsupported_plants += 1;
            continue;
        }
        let beside = [[-1, 0, 0], [1, 0, 0], [0, 0, -1], [0, 0, 1], [0, 1, 0]]
            .iter()
            .any(|[dx, dy, dz]| {
                let at = want.block(bx + dx, by + dy, bz + dz);
                at.is_some_and(|s| case.name_of(s) == "minecraft:water")
            });
        let over = case.name_of(want.block(bx, by + 1, bz).unwrap());
        let under = case.name_of(want.block(bx, by - 1, bz).unwrap());
        if unticked(mine, theirs, beside, by) || berg_hole(mine, theirs, [over, under]) {
            continue;
        }
        let kind = (mine.to_owned(), theirs.to_owned());
        *tally.kinds.entry(kind).or_default() += 1;
    }
}

fn within(b: &BBox, [x, y, z]: [i32; 3]) -> bool {
    (b.min[0]..=b.max[0]).contains(&x)
        && (b.min[1]..=b.max[1]).contains(&y)
        && (b.min[2]..=b.max[2]).contains(&z)
}

/// How many blocks of the chunk the boxes hold, counting a block once for each box.
fn blocks_in(boxes: &[BBox], (x, z): Pos) -> usize {
    let span = |min: i32, max: i32| usize::try_from(max - min + 1).unwrap_or(0);
    boxes
        .iter()
        .map(|b| {
            span(b.min[0].max(x * 16), b.max[0].min(x * 16 + 15))
                * span(b.min[1], b.max[1])
                * span(b.min[2].max(z * 16), b.max[2].min(z * 16 + 15))
        })
        .sum()
}

/// Compares the block entities of `boxes` that lie in the chunk.
fn compare_entities(
    world: &FeatureWorld,
    want: &loam_world::Chunk,
    boxes: &[BBox],
    tally: &mut Tally,
) {
    let inside = |at: [i32; 3]| boxes.iter().any(|b| within(b, at));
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

/// Replays the recording up to the first `limit` chunks of each family.
fn compare_seed(
    case: &Case,
    dir: &Path,
    catalog: &Arc<Catalog>,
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
    let recorded: Vec<Pos> = manifest["targets"]
        .as_array()
        .unwrap()
        .iter()
        .map(pair)
        .collect();
    let mut targets = BTreeSet::new();
    for family in FAMILIES {
        targets.extend(
            recorded
                .iter()
                .filter(|&&at| !piece_boxes(&structures, &world, at, &[family]).is_empty())
                .take(limit),
        );
    }
    let targets: Vec<Pos> = targets.into_iter().collect();
    let plan = Plan::new(&order(&file, case.stem.dimension_type), &targets);
    let mut regions = WorldFolder::new(recording)
        .dimension(case.stem.dimension_type, false)
        .unwrap();
    plan.run(&mut world, |world, (x, z)| {
        let nbt = regions.read_nbt(x, z).unwrap().unwrap();
        let want = case.codec.decode(&nbt).unwrap();
        let boxes = piece_boxes(&structures, world, (x, z), &FAMILIES);
        compare(case, world, &want, (x, z), &boxes, tally);
        compare_entities(world, &want, &boxes, tally);
    });
}

#[test]
fn pieces_match_the_reference_chunks() {
    let Some(dir) = vanilla_dir() else {
        eprintln!("skipped: no data/vanilla (run `cargo xtask extract-data`)");
        return;
    };
    let case = case(
        &dir,
        loam_vanilla::worldgen::stem::Stem::OVERWORLD,
        "structures",
    );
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
        compare_seed(&case, &dir, &catalog, seed, limit, &mut tally);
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
        "{} chunks with pieces, {} blocks compared, {wrong} differ, {} plants lost their support; {} block entities, {} differ",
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
