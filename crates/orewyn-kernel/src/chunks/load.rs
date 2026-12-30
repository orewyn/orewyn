//! Loading chunks from storage: a tick asks for the ones that entered memory, and a later one
//! applies what was read, so that no tick waits for storage
//! ([ADR-3231](../../../../docs/adr/ADR-3231-stored-chunks-load-beside-the-ticks.md)). Where a
//! world does nothing beside its ticks, the tick that asks also reads.

use std::sync::Arc;

use orewyn_shared::world::{Chunk, ChunkPos, Status};

use super::jobs::default_light;
use super::loads::{Read, Source, batches};
use super::world::WorldChunks;
use crate::kernel::tick::pool::Pool;

impl WorldChunks {
    /// Asks for the chunks that entered memory, nearest to a player first. With no storage
    /// there is nothing to read, and they are empty at once.
    pub(super) fn load(&mut self, pool: &Pool) {
        let mut pending = std::mem::take(&mut self.unloaded);
        if pending.is_empty() {
            return;
        }
        let near = |p: &ChunkPos| self.entries.get(p).and_then(|e| e.queued);
        pending.sort_unstable_by_key(|p| (near(p), *p));
        pending.dedup();
        let Some(source) = self.source() else {
            for pos in pending {
                let chunk = self.ungenerated(pos);
                self.set_loaded(pos, Some(chunk));
            }
            return;
        };
        if self.settings.beside_ticks {
            self.loads.ask(pool, &source, &pending);
        } else {
            self.read_now(pool, &source, &pending);
        }
    }

    /// Loads those of `wanted` that are in memory and not loaded before it returns, for a
    /// save that cannot wait for later ticks.
    pub(super) fn load_now(&mut self, pool: &Pool, wanted: &[ChunkPos]) {
        self.load(pool);
        let waiting = wanted.iter().copied().filter(|p| self.loading(*p));
        let waiting: Vec<ChunkPos> = waiting.collect();
        self.loads.forget(&waiting);
        if let Some(source) = self.source() {
            self.read_now(pool, &source, &waiting);
        }
    }

    /// Applies what has been read, in position order. When a read is done depends on the clock,
    /// so a recording notes what each tick applied, and its replay reads that in the tick.
    pub(super) fn take_loads(&mut self, pool: &Pool) {
        let read = match self.loads.replayed() {
            Some(asked) => {
                let source = self.source();
                source.map_or_else(Vec::new, |s| s.read_batches(pool, &asked))
            }
            None => self.loads.finished(),
        };
        let taken = self.apply_read(read);
        let log = &mut self.flights.log.loaded;
        log.extend(taken.iter().map(|p| (p.x, p.z)));
    }

    /// Whether the chunk is in memory and waits for storage.
    pub(super) fn loading(&self, pos: ChunkPos) -> bool {
        self.entries.get(&pos).is_some_and(|e| !e.loaded)
    }

    fn source(&self) -> Option<Source> {
        if let Some(template) = &self.template {
            return Some(Source::Template(Arc::clone(template)));
        }
        let storage = self.providers.storage.as_ref()?;
        Some(Source::Storage(Arc::clone(storage), self.ctx.world.clone()))
    }

    fn read_now(&mut self, pool: &Pool, source: &Source, pending: &[ChunkPos]) {
        let read = source.read_batches(pool, &batches(pending));
        self.apply_read(read);
    }

    /// Puts what was read in the chunks that still wait for it, in position order, and returns
    /// every position that was read.
    fn apply_read(&mut self, read: Vec<(Vec<ChunkPos>, Read)>) -> Vec<ChunkPos> {
        let mut chunks: Vec<(ChunkPos, Option<Option<Arc<Chunk>>>)> = Vec::new();
        for (positions, out) in read {
            match out {
                Ok(found) if found.len() == positions.len() => {
                    chunks.extend(positions.into_iter().zip(found.into_iter().map(Some)));
                }
                other => {
                    let why = other
                        .err()
                        .unwrap_or_else(|| "the wrong number of chunks came back".to_owned());
                    tracing::error!(
                        minecraft.world.id = %self.ctx.world,
                        exception.message = %why,
                        "chunks did not load"
                    );
                    chunks.extend(positions.into_iter().map(|p| (p, None)));
                }
            }
        }
        chunks.sort_unstable_by_key(|(pos, _)| *pos);
        let taken = chunks.iter().map(|(pos, _)| *pos).collect();
        for (pos, found) in chunks {
            if !self.loading(pos) {
                continue;
            }
            let chunk = found.map(|c| c.unwrap_or_else(|| Arc::new(self.absent(pos))));
            self.set_shared(pos, chunk);
        }
        taken
    }

    /// The chunk of a position that the storage or the template does not hold.
    fn absent(&self, pos: ChunkPos) -> Chunk {
        if self.template.is_some() {
            self.ungenerated(pos)
        } else {
            self.empty_chunk(pos)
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
            e.ticking = None;
        }
        self.changed(pos);
    }
}
