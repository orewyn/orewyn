//! A piece of the running world that worldgen placement reads and writes: a copy of some of
//! its chunks. Saplings, jigsaw blocks and `/place` use it.

use std::sync::Arc;

use orewyn_shared::world::behaviour::{BlockView, Built, Pos};
use orewyn_shared::world::{ChunkPos, Compound, Dimension};

use super::{ChunkData, Library, Region, State, StateRegistry, StructureEntity, flag};
use crate::vanilla::worldgen::biome::ChunkBiomes;
use crate::vanilla::worldgen::state::Anchors;

/// The copy that placement writes into.
#[expect(
    missing_debug_implementations,
    reason = "a copy of chunks has nothing short to print"
)]
pub struct Plot {
    /// The copied chunks as a region that placement takes.
    pub region: Region,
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
    pub fn copy(
        world: &dyn BlockView,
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
                    seen(pos, world.state(pos).unwrap_or(outside))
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
    pub fn block_entities(&self) -> impl Iterator<Item = (Pos, &Compound)> {
        self.chunks().flat_map(ChunkData::block_entities)
    }

    /// The chunks of the copy, as the writes left them.
    fn chunks(&self) -> impl Iterator<Item = &ChunkData> {
        self.chunks
            .iter()
            .filter_map(|(at, _)| self.region.chunk((at.x, at.z)))
    }

    /// Whether a block was written into a chunk that is not loaded. A write above or below
    /// the world is dropped and does not count.
    fn wrote_unloaded(&self, world: &dyn BlockView) -> bool {
        self.chunks.iter().any(|(chunk, states)| {
            let positions = (0..states.len()).map(|at| position(*chunk, self.bottom, at));
            let loaded = positions.clone().any(|p| world.state(p).is_some());
            let written = positions
                .zip(states)
                .any(|(p, before)| self.region.get(p[0], p[1], p[2]) != *before);
            !loaded && written
        })
    }

    /// The blocks that differ from the running world, and whether one of the changes fell
    /// outside it.
    pub fn changes(&self, world: &dyn BlockView) -> (Vec<(Pos, State)>, bool) {
        let mut out = Vec::new();
        let mut lost = false;
        for (chunk, states) in &self.chunks {
            for (at, before) in states.iter().enumerate() {
                let pos = position(*chunk, self.bottom, at);
                let new = self.region.get(pos[0], pos[1], pos[2]);
                let old = world.state(pos);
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

impl Plot {
    /// What placing into the copy made: the changed blocks, full ones first, and the block
    /// entities and entities of loaded positions.
    pub fn built(&self, world: &dyn BlockView) -> Built {
        let (mut blocks, _) = self.changes(world);
        let unloaded = self.wrote_unloaded(world);
        full_first(&self.region.shared.registry, &mut blocks);
        let block_entities = self
            .block_entities()
            .filter(|(pos, _)| world.state(*pos).is_some())
            .map(|(pos, data)| (pos, data.clone()))
            .collect();
        let entities = self
            .chunks()
            .flat_map(ChunkData::entities)
            .map(StructureEntity::saved)
            .filter(|(pos, _)| world.state(*pos).is_some())
            .collect();
        Built {
            blocks,
            block_entities,
            entities,
            unloaded,
        }
    }
}

/// The full blocks first, so that what hangs on them stays.
pub fn full_first(states: &StateRegistry, blocks: &mut [(Pos, State)]) {
    blocks.sort_by_key(|(pos, state)| {
        let full = states.has(*state, flag::FULL_COLLISION);
        (!full, pos[1])
    });
}
