//! The blocks and block entities inside structure pieces, Loam's against a recorded chunk.

use std::collections::{BTreeMap, BTreeSet};

use loam_storage::anvil::block_entity_nbt;
use loam_vanilla::worldgen::features::FeatureWorld;
use loam_vanilla::worldgen::structure::BBox;

use crate::anvil_block_entity_parity::entity;
use crate::parity::Case;
use crate::replay::Pos;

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
pub struct Tally {
    pub chunks: usize,
    pub blocks: usize,
    pub unsupported_plants: usize,
    pub entities: usize,
    pub wrong_entities: Vec<String>,
    /// How often each pair of (generated, recorded) block names differs.
    pub kinds: BTreeMap<(String, String), usize>,
}

/// Compares the blocks of `boxes` that lie in `chunk`.
pub fn compare(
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
pub fn compare_entities(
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
