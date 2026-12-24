//! Whole chunks of a mangrove swamp against the `structures` recording of one seed
//! (`cargo xtask reference-chunks --set structures`), decorated in the order that vanilla
//! recorded. The samples of the features check reach no mangrove swamp. Without a recording
//! the test says so and passes, unless `OREWYN_PARITY_REQUIRE` is set.
#![allow(missing_docs, clippy::unwrap_used, reason = "a test file")]

use std::rc::Rc;
use std::sync::Arc;

use orewyn::storage::anvil::WorldFolder;
use orewyn::vanilla::worldgen::features::FeatureWorld;
use orewyn::vanilla::worldgen::stem::Stem;
use orewyn::vanilla::worldgen::structure::{BBox, Catalog, WorldStructures};

use crate::storage::parity::{case, vanilla_dir};
use crate::storage::replay::{Plan, Pos, order};
use crate::storage::structure_blocks::{Tally, compare};

const SEED: i64 = 424_242_424_242;
const CHUNKS: [Pos; 3] = [(321, -286), (322, -285), (321, -282)];

#[test]
fn mangrove_swamp_trees_match_the_reference_chunks() {
    let Some(dir) = vanilla_dir() else {
        eprintln!("skipped: no data/vanilla (run `cargo xtask extract-data`)");
        return;
    };
    let case = case(&dir, Stem::OVERWORLD, "structures");
    let Some(recording) = case
        .recorded_seeds()
        .into_iter()
        .find(|p| p.ends_with(SEED.to_string()))
    else {
        return;
    };
    let file = std::fs::read_to_string(recording.join("order.txt")).unwrap_or_default();
    let order = order(&file, case.stem.dimension_type);
    if !CHUNKS.iter().all(|at| order.contains(at)) {
        case.missing("the recording has no mangrove swamp: it is older than this check");
        return;
    }
    let mut world = FeatureWorld::for_stem(&dir, case.stem, SEED).unwrap();
    let catalog = Arc::new(Catalog::load(&dir).unwrap());
    world.set_structures(Rc::new(WorldStructures::new(catalog)));
    let mut regions = WorldFolder::new(&recording)
        .dimension(case.stem.dimension_type, false)
        .unwrap();
    let mut tally = Tally::default();
    let mut mangrove_logs = false;
    Plan::new(&order, &CHUNKS).run(&mut world, |world, (x, z)| {
        let nbt = regions.read_nbt(x, z).unwrap().unwrap();
        let want = case.codec.decode(&nbt).unwrap();
        let extent = case.stem.dimension;
        let whole = BBox {
            min: [x * 16, extent.min_y, z * 16],
            max: [x * 16 + 15, extent.min_y + extent.height - 1, z * 16 + 15],
        };
        compare(
            &case,
            world,
            &want,
            (x, z),
            (&[whole], &[whole]),
            &[],
            &mut tally,
        );
        mangrove_logs |= (60..100).any(|y| {
            (0..256).any(|i| {
                let state = want.block(x * 16 + i % 16, y, z * 16 + i / 16);
                state.is_some_and(|s| case.name_of(s) == "minecraft:mangrove_log")
            })
        });
    });
    assert!(mangrove_logs, "the chunks hold no mangrove tree");
    assert_eq!(tally.chunks, CHUNKS.len());
    assert!(tally.kinds.is_empty(), "differences: {:?}", tally.kinds);
}
