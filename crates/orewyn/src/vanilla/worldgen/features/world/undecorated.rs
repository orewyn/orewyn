//! Terrain as decoration reads and writes it, before anything is placed.

use std::sync::Arc;

use super::FeatureWorld;
use crate::vanilla::worldgen::biome::ChunkBiomes;
use crate::vanilla::worldgen::features::region::ChunkData;
use crate::vanilla::worldgen::features::registry::State;
use crate::vanilla::worldgen::terrain::{Block, ChunkBuffer};

impl FeatureWorld {
    /// The terrain of the chunk at `pos` as decoration reads and writes it.
    #[must_use]
    pub fn undecorated(
        &self,
        pos: (i32, i32),
        buffer: &ChunkBuffer,
        biomes: Arc<ChunkBiomes>,
    ) -> ChunkData {
        let registry = &self.region.shared.registry;
        let mut states: Vec<State> = Vec::new();
        let air = registry.default_state("minecraft:air").unwrap_or(0);
        // Terrain has few different blocks, in long runs: parse each once for the chunk.
        let mut known: Vec<(Block, State)> = Vec::new();
        let mut last = (Block::air(), air);
        for y in self.region.min_y()..=self.region.max_y() {
            for z in 0..16 {
                for x in 0..16 {
                    let block = buffer.get(pos.0 * 16 + x, y, pos.1 * 16 + z);
                    if block != last.0 {
                        let found = known.iter().find(|(b, _)| *b == block).map(|(_, s)| *s);
                        let state = found.unwrap_or_else(|| {
                            let state = registry.parse(block.as_str()).unwrap_or(air);
                            known.push((block, state));
                            state
                        });
                        last = (block, state);
                    }
                    states.push(last.1);
                }
            }
        }
        ChunkData::new(states, biomes)
    }
}
