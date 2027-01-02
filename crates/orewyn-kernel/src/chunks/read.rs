//! Reading chunks without loading them into the world.

use crate::model::world_storage::WorldStorage;
use std::sync::Arc;

use orewyn_shared::world::{Chunk, ChunkPos, Status};

use super::world::WorldChunks;
use crate::kernel::tick::pool::Pool;
use crate::model::packed_chunk::PackedChunk;

type Found = Result<Vec<Option<Arc<Chunk>>>, String>;

impl WorldChunks {
    /// Whether the generator's new chunks come with animals.
    pub(crate) fn has_animals(&self) -> bool {
        self.pipeline.animals
    }

    /// How many chunks are in memory.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether no chunk is in memory.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The chunk at `pos` if it is at `full`.
    #[must_use]
    pub fn full(&self, pos: ChunkPos) -> Option<Arc<Chunk>> {
        self.full_entry(pos).map(Arc::clone)
    }

    /// As [`WorldChunks::full`], for a read on the workers: a clone of the `Arc` for each
    /// block read would make them all write the same reference count.
    pub(crate) fn full_entry(&self, pos: ChunkPos) -> Option<&Arc<Chunk>> {
        let c = self.entries.get(&pos)?.chunk.as_ref()?;
        (c.status == Status::Full).then_some(c)
    }

    /// The chunk at `pos` at any status.
    #[must_use]
    pub fn get(&self, pos: ChunkPos) -> Option<Arc<Chunk>> {
        self.entries.get(&pos)?.chunk.clone()
    }

    /// The `full` chunk at each position: the loaded one, else the held one, else the
    /// template's in a copy, else the stored one. `None` for a chunk that none of them has. Nothing is generated, nothing
    /// enters the world, and nothing is saved.
    ///
    /// # Errors
    ///
    /// A chunk that storage cannot read.
    pub fn read_stored(&self, pool: &Pool, at: &[ChunkPos]) -> Found {
        let mut out: Vec<_> = at.iter().map(|p| self.full(*p)).collect();
        let missing: Vec<ChunkPos> = at
            .iter()
            .zip(&out)
            .filter_map(|(p, c)| c.is_none().then_some(*p))
            .collect();
        if missing.is_empty() {
            return Ok(out);
        }
        let template = self.template.as_ref();
        let storage = self.providers.storage.as_ref();
        let world = self.ctx.world.as_str();
        let held: Vec<_> = missing.iter().map(|p| self.held_full(*p)).collect();
        let rest: Vec<ChunkPos> = missing
            .iter()
            .zip(&held)
            .filter_map(|(p, c)| c.is_none().then_some(*p))
            .collect();
        let mut job = [None];
        pool.map(&mut job, |slot| {
            let found = match (template, storage) {
                (Some(template), _) => template.chunks(&rest),
                (None, Some(storage)) => stored(storage.as_ref(), world, &rest),
                (None, None) => Ok(vec![None; rest.len()]),
            };
            *slot = Some(found.and_then(|found| merged(&held, found)));
        });
        let [done] = job;
        let mut found = done.ok_or("the read did not run")??.into_iter();
        for slot in out.iter_mut().filter(|c| c.is_none()) {
            *slot = found.next().flatten();
        }
        Ok(out)
    }
}

/// The held chunks where there are some, and what was found in the gaps, in order.
fn merged(held: &[Option<&Arc<PackedChunk>>], found: Vec<Option<Arc<Chunk>>>) -> Found {
    let mut found = found.into_iter();
    held.iter()
        .map(|held| match held {
            Some(held) => held.unpack().map(|c| Some(Arc::new(c))),
            None => Ok(found.next().flatten()),
        })
        .collect()
}

fn stored(storage: &dyn WorldStorage, world: &str, at: &[ChunkPos]) -> Found {
    let chunks = storage.load(world, at)?;
    if chunks.len() != at.len() {
        return Err("storage answered with the wrong number of chunks".to_owned());
    }
    Ok(chunks
        .into_iter()
        .map(|c| c.filter(|c| c.status == Status::Full).map(Arc::new))
        .collect())
}
