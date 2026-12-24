//! The blocks and block entities inside structure pieces, orewyn's against a recorded chunk.

use std::collections::{BTreeMap, BTreeSet};

use orewyn::storage::anvil::block_entity_nbt;
use orewyn::vanilla::worldgen::features::FeatureWorld;
use orewyn::vanilla::worldgen::structure::BBox;
use orewyn_shared::world::ChunkPos;

use crate::storage::anvil_block_entity_parity::entity;
use crate::storage::parity::Case;
use crate::storage::replay::Pos;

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

/// Air next to water under the sea level: a block that broke and whose fluid tick had not run
/// when one of the two worlds was saved.
fn unticked(mine: &str, theirs: &str, beside_water: bool, y: i32) -> bool {
    let pair = [mine, theirs];
    pair.contains(&"minecraft:air") && pair.contains(&"minecraft:water") && beside_water && y < 63
}

/// A one-block hole in solid iceberg ice, on one side or the other. It is terrain, not a piece:
/// the same two blocks of seed 12345 differ with no monument placed at all (ADR 0440).
///
/// ponytail: upgrade path: find the draw of the `iceberg` feature that differs and drop this.
fn berg_hole(mine: &str, theirs: &str, above_below: [&str; 2]) -> bool {
    let pair = [mine, theirs];
    pair.contains(&"minecraft:packed_ice")
        && pair.contains(&"minecraft:water")
        && above_below == ["minecraft:packed_ice"; 2]
}

#[derive(Default)]
pub struct Tally {
    pub chunks: usize,
    pub blocks: usize,
    pub unsupported_plants: usize,
    pub entities: usize,
    pub wrong_entities: Vec<String>,
    /// The recorded chest minecarts compared; also counted in `entities`.
    pub carts: usize,
    /// How often each pair of (generated, recorded) block names differs.
    pub kinds: BTreeMap<(String, String), usize>,
    pub saved: usize,
    pub wrong_saved: Vec<String>,
}

/// The structures compared together, and how far their blocks reach.
pub struct Group {
    /// What the structure IDs start with.
    pub kinds: &'static [&'static str],
    /// How far below the boxes of the pieces blocks are placed.
    pub below: i32,
    /// How far beside the boxes of the pieces blocks are placed.
    pub beside: i32,
    /// The blocks that the structures grow outside their boxes. When there are any, only they
    /// are compared there, so that the features around a structure do not count against it.
    pub grows: &'static [&'static str],
    /// Whether only chunks where vanilla spawned a chest minecart are compared.
    pub carts: bool,
}

impl Group {
    /// The structures of `kinds`, whose blocks stay inside their boxes.
    pub const fn boxed(kinds: &'static [&'static str]) -> Self {
        Self {
            kinds,
            below: 0,
            beside: 0,
            grows: &[],
            carts: false,
        }
    }
}

/// Compares the blocks of `boxes` that lie in `chunk`.
pub fn compare(
    case: &Case,
    world: &FeatureWorld,
    want: &orewyn_shared::world::Chunk,
    (x, z): Pos,
    (boxes, pieces): (&[BBox], &[BBox]),
    grows: &[&str],
    tally: &mut Tally,
) {
    let inside_pieces = |at| pieces.iter().any(|b| within(b, at));
    let counts = |at, mine: &str, theirs: &str| {
        grows.is_empty() || grows.contains(&mine) || grows.contains(&theirs) || inside_pieces(at)
    };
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
        if mine == theirs || !counts([bx, by, bz], mine, theirs) {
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

pub fn within(b: &BBox, [x, y, z]: [i32; 3]) -> bool {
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
pub fn compare_entities(
    world: &FeatureWorld,
    want: &orewyn_shared::world::Chunk,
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
