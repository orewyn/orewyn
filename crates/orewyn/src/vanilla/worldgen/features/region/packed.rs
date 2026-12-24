//! A terrain chunk kept small: most of its chunk sections hold one state or few.

use std::collections::BTreeMap;
use std::sync::Arc;

use orewyn_shared::world::Compound;

use super::ChunkData;
use crate::vanilla::worldgen::biome::ChunkBiomes;
use crate::vanilla::worldgen::features::registry::State;

const SECTION: usize = 4096;

enum Section {
    /// Every block is this state.
    Uniform(State),
    /// The states, when all of them fit 16 bits.
    Narrow(Box<[u16]>),
    Wide(Box<[State]>),
}

/// A chunk as the terrain step leaves it, without its heightmaps.
pub struct PackedChunk {
    sections: Vec<Section>,
    biomes: Arc<ChunkBiomes>,
    post_process: Vec<[i32; 3]>,
    block_entities: BTreeMap<[i32; 3], Compound>,
}

fn pack(states: &[State]) -> Section {
    match states.first() {
        Some(first) if states.iter().all(|s| s == first) => Section::Uniform(*first),
        _ => states
            .iter()
            .map(|s| u16::try_from(*s))
            .collect::<Result<Box<[u16]>, _>>()
            .map_or_else(|_| Section::Wide(states.into()), Section::Narrow),
    }
}

impl PackedChunk {
    /// Packs `chunk`. Its heightmaps are left out.
    #[must_use]
    pub fn new(chunk: &ChunkData) -> Self {
        Self {
            sections: chunk.states.chunks(SECTION).map(pack).collect(),
            biomes: Arc::clone(&chunk.biomes),
            post_process: chunk.post_process.clone(),
            block_entities: chunk.block_entities.clone(),
        }
    }

    /// The chunk again, for decoration to write into.
    #[must_use]
    pub fn unpack(&self) -> ChunkData {
        let mut states = Vec::with_capacity(self.sections.len() * SECTION);
        for section in &self.sections {
            match section {
                Section::Uniform(state) => states.resize(states.len() + SECTION, *state),
                Section::Narrow(s) => states.extend(s.iter().map(|s| State::from(*s))),
                Section::Wide(s) => states.extend_from_slice(s),
            }
        }
        let mut chunk = ChunkData::new(states, Arc::clone(&self.biomes));
        chunk.post_process.clone_from(&self.post_process);
        chunk.block_entities.clone_from(&self.block_entities);
        chunk
    }
}
