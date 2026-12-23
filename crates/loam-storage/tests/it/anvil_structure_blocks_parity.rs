//! The blocks of structures against the chunks the vanilla server wrote with structures
//! (`cargo xtask reference-chunks --set structures`): every block and block entity inside the box
//! of a piece and around it where its group reaches, and what the start chunks save, in a world
//! decorated in the order that vanilla recorded. Without a recording
//! the test says so and passes. `LOAM_PARITY_ALL=1` compares every chunk with such a piece, which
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

use loam_storage::anvil::WorldFolder;
use loam_vanilla::worldgen::features::FeatureWorld;
use loam_vanilla::worldgen::stem::Stem;
use loam_vanilla::worldgen::structure::{BBox, Catalog, Start, WorldStructures};

use crate::parity::{Case, case, read_json, vanilla_dir};
use crate::replay::{Plan, Pos, order, pair};
use crate::structure_blocks::{Group, Tally, compare, compare_entities};
use crate::structure_nbt::same_saved_starts;

fn in_group(structures: &WorldStructures, start: &Start, group: &Group) -> bool {
    let id = &structures.catalog().structures[start.structure].id;
    group.kinds.iter().any(|kind| id.starts_with(kind))
}

/// The boxes of the pieces of `group` that reach the chunk, widened by `(below, beside)`.
fn piece_boxes(
    structures: &WorldStructures,
    world: &FeatureWorld,
    chunk: Pos,
    group: &Group,
    (below, beside): (i32, i32),
) -> Vec<BBox> {
    let near = structures.references(world.terrain(), chunk).unwrap();
    near.iter()
        .filter(|s| in_group(structures, s, group))
        .flat_map(|s| s.piece_boxes().collect::<Vec<_>>())
        .map(|mut b| {
            b.min = [b.min[0] - beside, b.min[1] - below, b.min[2] - beside];
            b.max = [b.max[0] + beside, b.max[1], b.max[2] + beside];
            b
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
    (groups, limit): (&[Group], usize),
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
    for group in groups {
        let reach = (group.below, group.beside);
        let mine: Vec<Pos> = targets
            .iter()
            .copied()
            .filter(|&at| !piece_boxes(&structures, &world, at, group, reach).is_empty())
            .take(limit)
            .collect();
        assert!(
            !mine.is_empty(),
            "the recording of seed {seed} holds none of {:?}: record it again",
            group.kinds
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
            let boxes = piece_boxes(&structures, world, (x, z), group, reach);
            let pieces = piece_boxes(&structures, world, (x, z), group, (0, 0));
            compare(
                case,
                world,
                &want,
                (x, z),
                (&boxes, &pieces),
                group.grows,
                tally,
            );
            compare_entities(world, &want, &boxes, tally);
            let own = structures.starts(world.terrain(), (x, z)).unwrap();
            let own: Vec<_> = own
                .iter()
                .filter(|s| in_group(&structures, s, group))
                .cloned()
                .collect();
            let at = (seed, x, z);
            tally.saved += same_saved_starts(&structures, &own, &nbt, at, &mut tally.wrong_saved);
        });
    }
}

/// Compares the structures of `groups` in the recordings of a dimension.
fn check(stem: Stem, groups: &[Group]) {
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
    for line in tally.wrong_saved.iter().take(20) {
        eprintln!("{line}");
    }
    eprintln!(
        "{} saved starts, {} differ",
        tally.saved,
        tally.wrong_saved.len()
    );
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
    assert!(tally.wrong_saved.is_empty());
}

#[test]
fn overworld_structures_match_the_reference_chunks() {
    check(
        Stem::OVERWORLD,
        &[
            Group::boxed(&[
                "minecraft:village_",
                "minecraft:stronghold",
                "minecraft:mineshaft",
            ]),
            // The cobblestone foundation of a mansion lies under its pieces.
            Group {
                below: 8,
                ..Group::boxed(&["minecraft:mansion"])
            },
            // The cellar of a desert pyramid lies under its box.
            Group {
                below: 16,
                ..Group::boxed(&[
                    "minecraft:desert_pyramid",
                    "minecraft:jungle_pyramid",
                    "minecraft:swamp_hut",
                ])
            },
            // The netherrack of a ruined portal and its drips reach around the template.
            Group {
                below: 12,
                beside: 14,
                grows: &[
                    "minecraft:netherrack",
                    "minecraft:magma_block",
                    "minecraft:jungle_leaves",
                ],
                ..Group::boxed(&["minecraft:igloo", "minecraft:ruined_portal"])
            },
        ],
    );
}

#[test]
fn end_structures_match_the_reference_chunks() {
    check(Stem::END, &[Group::boxed(&["minecraft:end_city"])]);
}

#[test]
fn nether_structures_match_the_reference_chunks() {
    check(
        Stem::NETHER,
        &[
            Group::boxed(&["minecraft:fortress"]),
            Group::boxed(&["minecraft:bastion_remnant"]),
            Group::boxed(&["minecraft:nether_fossil"]),
            // As in the overworld, netherrack and magma grow around a ruined portal.
            Group {
                below: 12,
                beside: 14,
                grows: &["minecraft:netherrack", "minecraft:magma_block"],
                ..Group::boxed(&["minecraft:ruined_portal"])
            },
        ],
    );
}
