//! The blocks of structures against the chunks the vanilla server wrote with structures
//! (`cargo xtask reference-chunks --set structures`): every block and block entity around the
//! pieces of the wanted structures, and what their start chunks save, in a world decorated in
//! the order that vanilla recorded. Without a recording a test says so and passes.
//! `LOAM_PARITY_ALL=1` compares every chunk of them, which needs `--release`; the default
//! takes the first four of each seed.

use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;

use loam_storage::anvil::WorldFolder;
use loam_vanilla::worldgen::features::FeatureWorld;
use loam_vanilla::worldgen::stem::Stem;
use loam_vanilla::worldgen::structure::{BBox, Catalog, Start, WorldStructures};

use crate::parity::{Case, case, read_json, vanilla_dir};
use crate::replay::{Plan, Pos, order, pair};
use crate::structure_nbt::same_saved_starts;

mod compare;

use compare::{Tally, compare, compare_entities};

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
    world.remember_placements();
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
