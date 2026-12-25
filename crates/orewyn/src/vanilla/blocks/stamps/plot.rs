//! A piece of the running world that worldgen placement reads and writes: a copy of some of
//! its chunks.

use std::sync::Arc;

use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::{ChunkPos, Compound, Dimension};

use crate::vanilla::blocks::level::World;
use crate::vanilla::worldgen::biome::ChunkBiomes;
use crate::vanilla::worldgen::features::{ChunkData, Library, Region, State, flag};
use crate::vanilla::worldgen::state::Anchors;

pub(crate) struct Plot {
    pub(crate) region: Region,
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
    /// Copies `height` blocks from `bottom` of the chunks. `seen` changes what the copy
    /// holds at a position.
    pub(crate) fn copy(
        world: World<'_>,
        library: &Library,
        (bottom, height): (i32, i32),
        (centre, of): (ChunkPos, impl Iterator<Item = ChunkPos>),
        seen: impl Fn(Pos, State) -> State,
    ) -> Self {
        let extent = Dimension {
            min_y: bottom,
            height,
            sky_light: true,
        };
        let anchors = Anchors {
            min_y: bottom,
            height,
            sea_level: 63,
        };
        let no_seed = 0;
        let mut region = Region::new(Arc::clone(&library.shared), no_seed, extent, anchors);
        region.center = (centre.x, centre.z);
        let registry = &library.shared.registry;
        let outside = registry.default_state("minecraft:void_air").unwrap_or(0);
        let plains: Arc<str> = Arc::from("minecraft:plains");
        let mut chunks = Vec::new();
        for at in of {
            let states: Vec<State> = (0..usize::try_from(256 * height).unwrap_or(0))
                .map(|i| {
                    let pos = position(at, bottom, i);
                    seen(pos, world.view.state(pos).unwrap_or(outside))
                })
                .collect();
            let biomes = ChunkBiomes::new((at.x, at.z), (bottom, height), no_seed, |_, _, _| {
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

    /// The block entities that the writes into the copy made or filled, which starts with none.
    pub(crate) fn block_entities(&self) -> impl Iterator<Item = (Pos, &Compound)> {
        self.chunks
            .iter()
            .filter_map(|(at, _)| self.region.chunk((at.x, at.z)))
            .flat_map(ChunkData::block_entities)
    }

    /// The blocks that differ from the running world, and whether one of the changes fell
    /// outside it.
    pub(crate) fn changes(&self, world: World<'_>) -> (Vec<(Pos, State)>, bool) {
        let mut out = Vec::new();
        let mut lost = false;
        for (chunk, states) in &self.chunks {
            for (at, before) in states.iter().enumerate() {
                let pos = position(*chunk, self.bottom, at);
                let new = self.region.get(pos[0], pos[1], pos[2]);
                let old = world.view.state(pos);
                if old.is_some_and(|old| old != new) {
                    out.push((pos, new));
                } else if old.is_none() && new != *before {
                    lost = true;
                }
            }
        }
        (out, lost)
    }
}

/// The full blocks first, so that what hangs on them stays.
pub(crate) fn full_first(world: World<'_>, blocks: &mut [(Pos, State)]) {
    blocks.sort_by_key(|(pos, state)| {
        let full = world.flag(*state, flag::FULL_COLLISION);
        (!full, pos[1])
    });
}
