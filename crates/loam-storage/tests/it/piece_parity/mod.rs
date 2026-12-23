//! The blocks of structures against the chunks the vanilla server wrote with structures
//! (`cargo xtask reference-chunks --set structures`): every block and block entity around the
//! pieces of the wanted structures, and what their start chunks save, in a world decorated in
//! the order that vanilla recorded. Without a recording a test says so and passes.
//! `LOAM_PARITY_ALL=1` compares every chunk of them, which needs `--release`; the default
//! takes the first four of each seed.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;

use loam_storage::anvil::{WorldFolder, block_entity_nbt};
use loam_vanilla::worldgen::features::FeatureWorld;
use loam_vanilla::worldgen::stem::Stem;
use loam_vanilla::worldgen::structure::{BBox, Catalog, Start, WorldStructures};

use crate::anvil_block_entity_parity::entity;
use crate::parity::{Case, case, read_json, vanilla_dir};
use crate::replay::{Plan, Pos, order, pair};
use crate::structure_nbt::same_saved_starts;

/// The structures of one test and how far their blocks go.
pub struct Kinds {
    /// What the test calls them.
    pub label: &'static str,
    /// The structure IDs without their namespace.
    pub ids: &'static [&'static str],
    /// How far below the boxes of the pieces blocks are placed.
    pub below: i32,
    /// How far beside the boxes of the pieces blocks are placed.
    pub beside: i32,
    /// The blocks that the structures grow outside their boxes. When there are any, only they
    /// are compared there, so that the features around the structure do not count against it.
    pub grows: &'static [&'static str],
}

impl Kinds {
    fn wants(&self, structures: &WorldStructures, start: &Start) -> bool {
        let id = &structures.catalog().structures[start.structure].id;
        id.strip_prefix("minecraft:")
            .is_some_and(|id| self.ids.contains(&id))
    }
}

/// Plants that a feature put on ground which a later decoration replaced. Vanilla removes them
/// in the post-processing of the chunk, which `FeatureWorld` does not run.
///
/// ponytail: upgrade path: run the post-processing marks in `FeatureWorld` and drop this.
fn lost_support(mine: &str, theirs: &str, below: &str) -> bool {
    theirs == "minecraft:air"
        && matches!(
            (mine, below),
            (
                "minecraft:short_grass" | "minecraft:azure_bluet",
                "minecraft:sand" | "minecraft:gravel" | "minecraft:dirt_path"
            ) | ("minecraft:seagrass", "minecraft:magma_block")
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
    saved: usize,
    wrong_saved: Vec<String>,
}

/// Where the wanted pieces that reach the chunk place blocks.
fn boxes_of(
    kinds: &Kinds,
    (below, beside): (i32, i32),
    structures: &WorldStructures,
    world: &FeatureWorld,
    chunk: Pos,
) -> Vec<BBox> {
    let near = structures.references(world.terrain(), chunk).unwrap();
    near.iter()
        .filter(|s| kinds.wants(structures, s))
        .flat_map(|s| s.piece_boxes().collect::<Vec<_>>())
        .map(|mut b| {
            b.min = [b.min[0] - beside, b.min[1] - below, b.min[2] - beside];
            b.max = [b.max[0] + beside, b.max[1], b.max[2] + beside];
            b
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
    (boxes, pieces): (&[BBox], &[BBox]),
    kinds: &Kinds,
    tally: &mut Tally,
) {
    let grown = |name: &str| kinds.grows.contains(&name);
    let counts = |[x, y, z]: [i32; 3], mine: &str, theirs: &str| {
        kinds.grows.is_empty()
            || grown(mine)
            || grown(theirs)
            || pieces.iter().any(|b| b.contains([x, y, z]))
    };
    tally.chunks += 1;
    let got = |[x, y, z]: [i32; 3]| Some(world.state(x, y, z));
    let at = loam_world::ChunkPos { x, z };
    // What flowed or bubbled after generation is the fluid step, not the pieces.
    let (real, _) = case.block_differences(want, at, got);
    let real: BTreeSet<[i32; 3]> = real.into_iter().collect();
    for b in boxes {
        for by in b.min[1]..=b.max[1] {
            for bz in b.min[2].max(z * 16)..=b.max[2].min(z * 16 + 15) {
                for bx in b.min[0].max(x * 16)..=b.max[0].min(x * 16 + 15) {
                    tally.blocks += 1;
                    let mine = case.name_of(world.state(bx, by, bz));
                    let theirs = case.name_of(want.block(bx, by, bz).unwrap());
                    let at = [bx, by, bz];
                    if mine != theirs && real.contains(&at) && counts(at, mine, theirs) {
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

/// Replays the recording up to its first `limit` chunks of the structures.
fn compare_seed(
    kinds: &Kinds,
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
    let targets: Vec<Pos> = manifest["targets"]
        .as_array()
        .unwrap()
        .iter()
        .map(pair)
        .filter(|&at| {
            !boxes_of(kinds, (kinds.below, kinds.beside), &structures, &world, at).is_empty()
        })
        .take(limit)
        .collect();
    let plan = Plan::new(&order(&file, case.stem.dimension_type), &targets);
    let mut regions = WorldFolder::new(recording)
        .dimension(case.stem.dimension_type, false)
        .unwrap();
    plan.run(&mut world, |world, (x, z)| {
        let nbt = regions.read_nbt(x, z).unwrap().unwrap();
        let want = case.codec.decode(&nbt).unwrap();
        let around = (kinds.below, kinds.beside);
        let boxes = boxes_of(kinds, around, &structures, world, (x, z));
        let pieces = boxes_of(kinds, (0, 0), &structures, world, (x, z));
        compare(case, world, &want, (x, z), (&boxes, &pieces), kinds, tally);
        compare_entities(world, &want, &boxes, tally);
        let own = structures.starts(world.terrain(), (x, z)).unwrap();
        let own: Vec<_> = own
            .iter()
            .filter(|s| kinds.wants(&structures, s))
            .cloned()
            .collect();
        tally.saved += same_saved_starts(
            &structures,
            &own,
            &nbt,
            (seed, x, z),
            &mut tally.wrong_saved,
        );
    });
}

/// Compares the structures of `kinds` with the overworld recordings.
pub fn check(kinds: &Kinds) {
    let Some(dir) = vanilla_dir() else {
        eprintln!("skipped: no data/vanilla (run `cargo xtask extract-data`)");
        return;
    };
    let case = case(&dir, Stem::OVERWORLD, "structures");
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
        compare_seed(kinds, &case, &dir, &catalog, seed, limit, &mut tally);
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
    for line in tally.wrong_saved.iter().take(20) {
        eprintln!("{line}");
    }
    eprintln!(
        "{}: {} chunks, {} blocks compared, {wrong} differ, {} plants lost their support; {} block entities, {} differ",
        kinds.label,
        tally.chunks,
        tally.blocks,
        tally.unsupported_plants,
        tally.entities,
        tally.wrong_entities.len()
    );
    eprintln!(
        "{}: {} saved starts, {} differ",
        kinds.label,
        tally.saved,
        tally.wrong_saved.len()
    );
    assert!(
        tally.chunks > 0,
        "the recording holds none of the {}: record it again",
        kinds.label
    );
    assert_eq!(wrong, 0);
    assert!(tally.wrong_entities.is_empty());
    assert!(tally.wrong_saved.is_empty());
}
