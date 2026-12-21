//! What a plugin does to the chunks of a world: block writes, a reset to the template, and the
//! chunks that a new template is saved from.

use std::collections::BTreeMap;
use std::sync::Arc;

use loam_world::{Chunk, ChunkPos, Status};

use super::world::{Entry, WorldChunks};
use crate::tick::pool::Pool;

/// A block state to set at a position.
pub type BlockWrite = ([i32; 3], u32);

/// What a batch of block writes did.
#[derive(Debug, Default)]
pub struct Written {
    /// The chunks that changed.
    pub chunks: Vec<ChunkPos>,
    /// Writes that found no loaded chunk.
    pub dropped: usize,
}

impl WorldChunks {
    /// Sets blocks. A copy loads the chunks that it needs from its template; other writes reach
    /// only chunks that are loaded. A shared chunk is copied before its first write.
    // ponytail: no block updates, light updates or neighbour reactions. Upgrade path: 0.2.1.
    pub fn write(&mut self, pool: &Pool, writes: &[BlockWrite]) -> Written {
        let mut by_chunk: BTreeMap<ChunkPos, Vec<BlockWrite>> = BTreeMap::new();
        for w in writes {
            let [x, _, z] = w.0;
            by_chunk
                .entry(ChunkPos::of_block(x, z))
                .or_default()
                .push(*w);
        }
        if self.template.is_some() {
            for pos in by_chunk.keys() {
                let e = self.entries.entry(*pos).or_insert_with(Entry::new);
                e.wanted_at = self.tick;
            }
            self.load(pool);
        }
        let mut out = Written::default();
        for (pos, writes) in by_chunk {
            if self.write_chunk(pos, &writes) {
                out.chunks.push(pos);
            } else {
                out.dropped += writes.len();
            }
        }
        out
    }

    fn write_chunk(&mut self, pos: ChunkPos, writes: &[BlockWrite]) -> bool {
        let Some(e) = self.entries.get_mut(&pos) else {
            return false;
        };
        let Some(chunk) = e.chunk.as_mut().filter(|c| c.status == Status::Full) else {
            return false;
        };
        let chunk = Arc::make_mut(chunk);
        let mut columns = std::collections::BTreeSet::new();
        for ([x, y, z], state) in writes {
            if chunk.set_block(*x, *y, *z, *state).is_some() {
                columns.insert((x & 15, z & 15));
            }
        }
        if let Some(blocks) = &self.settings.blocks {
            for (x, z) in columns {
                let at = |v: i32| usize::try_from(v).unwrap_or(0);
                chunk.refresh_column(at(x), at(z), blocks);
            }
        }
        e.version += 1;
        e.written = true;
        true
    }

    /// Drops every change and every loaded chunk; they load again from the template.
    pub fn reset(&mut self) {
        self.entries.clear();
    }

    /// Every chunk that a template saved from this world has: the loaded `full` ones, and the
    /// ones of its own template that are not loaded.
    ///
    /// # Errors
    ///
    /// A template chunk that cannot be read.
    pub fn snapshot(&self) -> Result<Vec<Arc<Chunk>>, String> {
        let mut out = self.full_chunks();
        if let Some(t) = &self.template {
            let rest: Vec<ChunkPos> = t
                .positions()
                .iter()
                .filter(|p| !out.contains_key(p))
                .copied()
                .collect();
            for chunk in t.chunks(&rest)?.into_iter().flatten() {
                out.insert(chunk.pos, chunk);
            }
        }
        Ok(out.into_values().collect())
    }
}
