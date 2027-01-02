//! A chunk on its way to storage, shared with the running world that holds it
//! ([ADR-2924](../../../../docs/adr/ADR-2924-a-save-shares-the-chunk-and-streams-its-nbt.md)).

use std::sync::Arc;

use orewyn_shared::world::ticks::ChunkTicks;
use orewyn_shared::world::{Chunk, SavedBoat, SavedCart, SavedFall};

/// What a running world holds of a chunk beside its data. Each value that is stated replaces
/// that of the chunk when it is saved.
#[derive(Debug, Clone, Default)]
pub struct Held {
    /// The scheduled ticks that wait.
    pub ticks: Option<ChunkTicks>,
    /// How long players have stayed near the chunk, in ticks.
    pub inhabited_time: Option<u64>,
    /// The falling blocks.
    pub falling: Option<Vec<SavedFall>>,
    /// The minecarts.
    pub minecarts: Option<Vec<SavedCart>>,
    /// The boats.
    pub boats: Option<Vec<SavedBoat>>,
}

impl Held {
    /// Whether [`Self::apply`] would change `chunk`.
    #[must_use]
    pub fn changes(&self, chunk: &Chunk) -> bool {
        self.ticks.as_ref().is_some_and(|t| *t != *chunk.ticks)
            || self
                .inhabited_time
                .is_some_and(|t| t != chunk.inhabited_time())
            || self.falling.is_some() && self.falling != chunk.falling
            || self.minecarts.is_some() && self.minecarts != chunk.minecarts
            || self.boats.is_some() && self.boats != chunk.boats
    }

    /// Writes what is stated into `chunk`.
    pub fn apply(&self, chunk: &mut Chunk) {
        if let Some(ticks) = &self.ticks {
            chunk.ticks = ticks.clone().into();
        }
        if let Some(time) = self.inhabited_time {
            // Data that is no compound is kept as it is.
            let _ = chunk.set_inhabited_time(time);
        }
        if let Some(falling) = &self.falling {
            chunk.falling = Some(falling.clone());
        }
        if let Some(minecarts) = &self.minecarts {
            chunk.minecarts = Some(minecarts.clone());
        }
        if let Some(boats) = &self.boats {
            chunk.boats = Some(boats.clone());
        }
    }
}

/// A chunk to save: the data as the world shares it, and what the world holds beside it.
#[derive(Debug, Clone)]
pub struct Saving {
    /// The chunk.
    pub chunk: Arc<Chunk>,
    /// What replaces parts of it.
    pub held: Held,
}

impl Saving {
    /// The chunk with everything written into it: shared, unless that changes it.
    #[must_use]
    pub fn shared(&self) -> Arc<Chunk> {
        if self.held.changes(&self.chunk) {
            Arc::new(self.whole())
        } else {
            Arc::clone(&self.chunk)
        }
    }

    /// A copy of the chunk with everything written into it, for a storage that keeps chunks.
    #[must_use]
    pub fn whole(&self) -> Chunk {
        let mut chunk = (*self.chunk).clone();
        self.held.apply(&mut chunk);
        chunk
    }
}
