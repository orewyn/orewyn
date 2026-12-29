//! Loading chunks from storage.

use std::sync::Arc;

use orewyn_shared::world::{Chunk, ChunkPos, Status};

use super::jobs::default_light;
use super::template::Template;
use super::world::WorldChunks;
use crate::kernel::tick::pool::Pool;

type Loaded = Result<Vec<Option<Chunk>>, String>;
type Shared = Result<Vec<Option<Arc<Chunk>>>, String>;

/// Positions that one storage call loads.
const LOAD_BATCH: usize = 16;

impl WorldChunks {
    /// Loads the chunks that entered memory: from storage, or empty with no storage.
    pub(super) fn load(&mut self, pool: &Pool) {
        let mut pending = std::mem::take(&mut self.unloaded);
        pending.sort_unstable();
        if pending.is_empty() {
            return;
        }
        if let Some(template) = self.template.clone() {
            self.load_copy(pool, &template, &pending);
            return;
        }
        let Some(storage) = self.providers.storage.clone() else {
            for pos in pending {
                let chunk = self.ungenerated(pos);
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
                    tracing::error!(
                        minecraft.world.id = %self.ctx.world,
                        exception.message = %why,
                        "chunks did not load"
                    );
                    for pos in positions {
                        self.set_loaded(pos, None);
                    }
                }
            }
        }
    }

    /// The chunks of a copy: the template's, shared, or else empty ones for the generator to
    /// make; with no generator they are void, and finished.
    fn load_copy(&mut self, pool: &Pool, template: &Template, pending: &[ChunkPos]) {
        let mut batches: Vec<(&[ChunkPos], Option<Shared>)> =
            pending.chunks(LOAD_BATCH).map(|c| (c, None)).collect();
        pool.map(&mut batches, |(positions, out)| {
            *out = Some(template.chunks(positions));
        });
        for (positions, out) in batches {
            let found = match out {
                Some(Ok(found)) => found,
                Some(Err(why)) => {
                    tracing::error!(
                        minecraft.world.id = %self.ctx.world,
                        exception.message = %why,
                        "template chunks did not load"
                    );
                    for p in positions {
                        self.set_shared(*p, None);
                    }
                    continue;
                }
                None => continue,
            };
            for (pos, chunk) in positions.iter().zip(found) {
                let chunk = chunk.unwrap_or_else(|| Arc::new(self.ungenerated(*pos)));
                self.set_shared(*pos, Some(chunk));
            }
        }
    }

    /// A chunk of nothing: every block air, every biome the default, not lit.
    pub(super) fn empty_chunk(&self, pos: ChunkPos) -> Chunk {
        let s = &self.settings;
        Chunk::empty(pos, s.dimension, s.formats, s.air, s.biome)
    }

    /// A chunk that no storage holds: empty for the generator and the lighting to finish, and
    /// finished already in a void world, so that a write reaches it at once.
    fn ungenerated(&self, pos: ChunkPos) -> Chunk {
        let mut chunk = self.empty_chunk(pos);
        if self.providers.generator.is_none() && self.providers.lighting.is_none() {
            chunk.light = default_light(chunk.dimension).into();
            chunk.status = Status::Full;
        }
        chunk
    }

    fn set_loaded(&mut self, pos: ChunkPos, chunk: Option<Chunk>) {
        self.set_shared(pos, chunk.map(Arc::new));
    }

    fn set_shared(&mut self, pos: ChunkPos, chunk: Option<Arc<Chunk>>) {
        let chunk = chunk.map(|c| self.with_heights(c));
        if let Some(e) = self.entries.get_mut(&pos) {
            e.loaded = true;
            e.failed = chunk.is_none();
            e.chunk = chunk;
        }
        self.changed(pos);
    }
}
