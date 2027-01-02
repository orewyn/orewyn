//! What the chunks of a copy do beyond other worlds: reset to the template, and give the chunks that a new template is saved from.

use std::collections::BTreeMap;
use std::sync::Arc;

use orewyn_shared::world::Preset;
use orewyn_shared::world::{Chunk, ChunkPos, Status};

use super::world::WorldChunks;

impl WorldChunks {
    /// Drops every change and every loaded chunk; they load again from the template.
    pub(crate) fn reset(&mut self) {
        self.carts.clear();
        self.boats.clear();
        self.arrived = super::entities::Arrived::default();
        self.kept.owed.clear();
        self.kept.lost.clear();
        self.populated.clear();
        self.entries.clear();
        self.simulated = None;
        // The blocks in the air of the template come back with its chunks.
        self.falls = crate::kernel::falling::Fallers::default();
        self.circuits.clear();
        self.viewers.clear();
        self.radii.other.clear();
        self.ahead.clear();
        self.unloaded.clear();
        self.behind.clear();
        self.leaving.clear();
        self.ready.clear();
        self.generated.clear();
        self.light_changes.clear();
        self.relight.clear();
        self.held = super::held::Held::default();
        self.away = super::packed::Away::default();
        self.recount_tickets();
    }

    /// Every chunk at `full`, by position.
    fn full_chunks(&self) -> BTreeMap<ChunkPos, Arc<Chunk>> {
        self.entries
            .iter()
            .filter_map(|(p, e)| Some((*p, Arc::clone(e.chunk.as_ref()?))))
            .filter(|(_, c)| c.status == Status::Full)
            .collect()
    }

    /// Every chunk that a template saved from this world has: the loaded `full` ones, the held
    /// ones, and the ones of its own template that are neither.
    ///
    /// # Errors
    ///
    /// A template chunk that cannot be read.
    pub(crate) fn snapshot(&self) -> Result<Vec<Arc<Chunk>>, String> {
        let mut out = self.unheld_snapshot()?;
        for held in self.away.held.values() {
            if held.status() == Status::Full {
                out.push(Arc::new(held.unpack()?));
            }
        }
        out.sort_by_key(|c| c.pos);
        Ok(out)
    }

    /// [`Self::snapshot`] without the held chunks, for a reader that unpacks them itself.
    ///
    /// # Errors
    ///
    /// A template chunk that cannot be read.
    pub(super) fn unheld_snapshot(&self) -> Result<Vec<Arc<Chunk>>, String> {
        let mut out = self.full_chunks();
        // The blocks in the air are the world's to say, not the loaded chunk's.
        for (pos, chunk) in &mut out {
            if self.falls.tracks(*pos) || self.carts.tracks(*pos) || self.boats.tracks(*pos) {
                self.falls.save(*pos, Arc::make_mut(chunk));
                self.carts.save(*pos, Arc::make_mut(chunk));
                self.boats.save(*pos, Arc::make_mut(chunk));
            }
        }
        if let Some(t) = &self.template {
            let rest: Vec<ChunkPos> = t
                .positions()
                .iter()
                .filter(|p| !out.contains_key(p) && self.held_full(**p).is_none())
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

    /// Whether this world is a copy of a template.
    pub(crate) fn is_copy(&self) -> bool {
        self.template.is_some()
    }

    /// The template that this world is a copy of.
    pub(super) fn template(&self) -> Option<&Arc<super::template::Template>> {
        self.template.as_ref()
    }

    /// The seed that the providers get.
    pub(crate) fn seed(&self) -> i64 {
        self.ctx.seed
    }

    /// The overworld preset that the providers get.
    pub(crate) fn preset(&self) -> &Preset {
        &self.ctx.preset
    }
}
