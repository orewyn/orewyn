//! The piece of the running world that a tree feature reads and writes: a copy of the 3 by 3
//! chunks around the sapling.

use std::sync::Arc;

use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::{ChunkPos, Dimension};

use crate::vanilla::blocks::families::growth::Cx;
use crate::vanilla::worldgen::biome::ChunkBiomes;
use crate::vanilla::worldgen::features::feature::Ctx;
use crate::vanilla::worldgen::features::{ChunkData, Library, Region, State, flag};
use crate::vanilla::worldgen::random::WorldgenRandom;
use crate::vanilla::worldgen::state::Anchors;

/// The blocks below and above the sapling that the copy holds: the roots and the tallest tree.
const BELOW: i32 = 16;
const HEIGHT: i32 = 64;

struct Plot {
    region: Region,
    bottom: i32,
    chunks: Vec<(ChunkPos, Vec<State>)>,
}

/// The position of the block at an index of the states of a chunk.
fn position(chunk: ChunkPos, bottom: i32, at: usize) -> Pos {
    let at = i32::try_from(at).unwrap_or(0);
    [
        (chunk.x << 4) + (at & 15),
        bottom + (at >> 8),
        (chunk.z << 4) + ((at >> 4) & 15),
    ]
}

impl Plot {
    fn copy(cx: Cx<'_>, library: &Library, origin: Pos, cleared: &[Pos]) -> Self {
        let bottom = origin[1] - BELOW;
        let extent = Dimension {
            min_y: bottom,
            height: HEIGHT,
            sky_light: true,
        };
        let anchors = Anchors {
            min_y: bottom,
            height: HEIGHT,
            sea_level: 63,
        };
        let seed = 0;
        let mut region = Region::new(Arc::clone(&library.shared), seed, extent, anchors);
        let centre = ChunkPos::of_block(origin[0], origin[2]);
        region.center = (centre.x, centre.z);
        let outside = cx.default_of("minecraft:void_air");
        let plains: Arc<str> = Arc::from("minecraft:plains");
        let mut chunks = Vec::new();
        for (dx, dz) in (-1..=1).flat_map(|x| (-1..=1).map(move |z| (x, z))) {
            let at = ChunkPos {
                x: centre.x + dx,
                z: centre.z + dz,
            };
            let states: Vec<State> = (0..(256 * HEIGHT) as usize)
                .map(|i| {
                    let pos = position(at, bottom, i);
                    let state = cx.w.view.state(pos).unwrap_or(outside);
                    if cleared.contains(&pos) {
                        left(cx, state)
                    } else {
                        state
                    }
                })
                .collect();
            let biomes = ChunkBiomes::new((at.x, at.z), (bottom, HEIGHT), seed, |_, _, _| {
                Arc::clone(&plains)
            });
            region.insert(
                (at.x, at.z),
                ChunkData::new(states.clone(), Arc::new(biomes)),
            );
            chunks.push((at, states));
        }
        Self {
            region,
            bottom,
            chunks,
        }
    }

    /// The blocks that differ from the running world; `None` when one is outside it.
    fn changes(&self, cx: Cx<'_>) -> Option<Vec<(Pos, State)>> {
        let mut out = Vec::new();
        for (chunk, states) in &self.chunks {
            for (at, before) in states.iter().enumerate() {
                let pos = position(*chunk, self.bottom, at);
                let new = self.region.get(pos[0], pos[1], pos[2]);
                let old = cx.w.view.state(pos);
                if old.is_some_and(|old| old != new) {
                    out.push((pos, new));
                } else if old.is_none() && new != *before {
                    return None;
                }
            }
        }
        Some(out)
    }
}

/// What stays where a sapling is taken away: water where it stood in water.
fn left(cx: Cx<'_>, state: State) -> State {
    if cx.w.prop(state, "waterlogged") == "true" {
        cx.default_of("minecraft:water")
    } else {
        cx.w.data.air
    }
}

/// Runs `place` on a copy of the world around `origin`, with the blocks of `cleared` gone.
/// Returns the blocks to set, the full blocks first so that what hangs on them stays; nothing
/// when `place` did nothing or a block fell outside the world.
pub(crate) fn run(
    cx: Cx<'_>,
    library: &Library,
    origin: Pos,
    cleared: &[Pos],
    seed: i64,
    place: impl FnOnce(&mut Ctx) -> bool,
) -> Vec<(Pos, State)> {
    let mut plot = Plot::copy(cx, library, origin, cleared);
    let mut random = WorldgenRandom::new(seed);
    let mut ctx = Ctx {
        region: &mut plot.region,
        random: &mut random,
        lib: library,
    };
    if !place(&mut ctx) {
        return Vec::new();
    }
    let mut blocks = plot.changes(cx).unwrap_or_default();
    blocks.sort_by_key(|(pos, state)| {
        let full = cx.w.flag(*state, flag::FULL_COLLISION);
        (!full, pos[1])
    });
    blocks
}

/// [`run`] for one feature of the data, such as `oak`, placed at `origin`.
pub(crate) fn feature(
    cx: Cx<'_>,
    library: &Library,
    name: &str,
    origin: Pos,
    cleared: &[Pos],
    seed: i64,
) -> Vec<(Pos, State)> {
    let name = serde_json::Value::String(format!("minecraft:{name}"));
    // A test grows each kind of tree, so a feature that cannot be read does not get this far.
    let Ok(found) = library.configured_from(&name) else {
        return Vec::new();
    };
    run(cx, library, origin, cleared, seed, |ctx| {
        found.place(ctx, origin)
    })
}
