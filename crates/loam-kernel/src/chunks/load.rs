//! Loading chunks from storage.

use std::sync::Arc;

use loam_world::{Chunk, ChunkPos};

use super::world::WorldChunks;
use crate::tick::pool::Pool;

type Loaded = Result<Vec<Option<Chunk>>, String>;

/// Positions that one storage call loads.
const LOAD_BATCH: usize = 16;

impl WorldChunks {
    /// Loads the chunks that entered memory: from storage, or empty with no storage.
    pub(super) fn load(&mut self, pool: &Pool) {
        let pending: Vec<ChunkPos> = self
            .entries
            .iter()
            .filter(|(_, e)| !e.loaded)
            .map(|(p, _)| *p)
            .collect();
        if pending.is_empty() {
            return;
        }
        let Some(storage) = self.providers.storage.clone() else {
            for pos in pending {
                let chunk = self.empty_chunk(pos);
                self.set_loaded(pos, Some(chunk));
            }
            return;
        };
        let world = self.ctx.world.clone();
        let mut batches: Vec<(Vec<ChunkPos>, Option<Loaded>)> = pending
            .chunks(LOAD_BATCH)
            .map(|c| (c.to_vec(), None))
            .collect();
        pool.map(&mut batches, |(positions, out)| {
            *out = Some(storage.load(&world, positions));
        });
        for (positions, out) in batches {
            match out {
                Some(Ok(chunks)) if chunks.len() == positions.len() => {
                    for (pos, chunk) in positions.into_iter().zip(chunks) {
                        let chunk = chunk.unwrap_or_else(|| self.empty_chunk(pos));
                        self.set_loaded(pos, Some(chunk));
                    }
                }
                other => {
                    let why = match other {
                        Some(Err(e)) => e,
                        _ => "storage answered with the wrong number of chunks".to_owned(),
                    };
                    tracing::error!(world = %self.ctx.world, "chunks did not load: {why}");
                    for pos in positions {
                        self.set_loaded(pos, None);
                    }
                }
            }
        }
    }

    fn set_loaded(&mut self, pos: ChunkPos, chunk: Option<Chunk>) {
        if let Some(e) = self.entries.get_mut(&pos) {
            e.loaded = true;
            e.failed = chunk.is_none();
            e.chunk = chunk.map(Arc::new);
        }
    }
}
