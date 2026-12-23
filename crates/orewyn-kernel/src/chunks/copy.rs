//! What the chunks of a copy do beyond other worlds: load for a write, reset to the template,
//! and give the chunks that a new template is saved from.

use std::collections::BTreeMap;
use std::sync::Arc;

use orewyn_world::behaviour::Pos;
use orewyn_world::{Chunk, ChunkPos, Status};

use super::world::{Entry, WorldChunks};
use crate::tick::pool::Pool;

impl WorldChunks {
    /// Loads the chunks of a copy that these blocks are in, so that a write reaches them before
    /// any player does. Other worlds write only to the chunks that are loaded.
    pub(crate) fn load_for_write(&mut self, pool: &Pool, blocks: impl Iterator<Item = Pos>) {
        if self.template.is_none() {
            return;
        }
        for [x, _, z] in blocks {
            let pos = ChunkPos::of_block(x, z);
            self.entries.entry(pos).or_insert_with(|| {
                self.unloaded.push(pos);
                Entry::default()
            });
        }
        self.load(pool);
    }

    /// Drops every change and every loaded chunk; they load again from the template.
    pub(crate) fn reset(&mut self) {
        self.entries.clear();
        self.viewers.clear();
        self.unloaded.clear();
        self.behind.clear();
        self.leaving.clear();
        self.ready.clear();
        self.light_changes.clear();
        self.relight.clear();
    }

    /// Every chunk at `full`, by position.
    fn full_chunks(&self) -> BTreeMap<ChunkPos, Arc<Chunk>> {
        self.entries
            .iter()
            .filter_map(|(p, e)| Some((*p, Arc::clone(e.chunk.as_ref()?))))
            .filter(|(_, c)| c.status == Status::Full)
            .collect()
    }

    /// Every chunk that a template saved from this world has: the loaded `full` ones, and the
    /// ones of its own template that are not loaded.
    ///
    /// # Errors
    ///
    /// A template chunk that cannot be read.
    pub(crate) fn snapshot(&self) -> Result<Vec<Arc<Chunk>>, String> {
        let mut out = self.full_chunks();
        // The blocks in the air are the world's to say, not the loaded chunk's.
        for (pos, chunk) in &mut out {
            if self.falls.tracks(*pos) {
                self.falls.save(*pos, Arc::make_mut(chunk));
            }
        }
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

    /// Makes these chunks a copy of `template`.
    pub(super) fn copy_of(mut self, template: Arc<super::template::Template>) -> Self {
        self.template = Some(template);
        self
    }

    /// The template that this world is a copy of.
    pub(super) fn template(&self) -> Option<&Arc<super::template::Template>> {
        self.template.as_ref()
    }

    /// The seed that the providers get.
    pub(crate) fn seed(&self) -> i64 {
        self.ctx.seed
    }
}
