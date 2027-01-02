//! The entity lists of the loaded chunks. The entities themselves live in the kernel store
//! ([ADR-0448](../../../../docs/adr/ADR-0448-entities-are-saved-with-their-chunk.md)); a chunk
//! holds them only as it was loaded or as it is about to be saved.

use std::collections::BTreeSet;
use std::sync::Arc;

use orewyn_shared::world::{ChunkPos, SavedEntity};

use super::world::WorldChunks;

/// The chunks with something for the kernel to take up.
#[derive(Debug, Default)]
pub(crate) struct Arrived {
    /// Those with stored entities.
    entities: Vec<ChunkPos>,
    /// Those with boats or minecarts whose riders have still to get in.
    pub(crate) boarding: BTreeSet<ChunkPos>,
}

impl WorldChunks {
    /// Takes note of a chunk that reached `full` with entities, for the kernel to take up.
    pub(crate) fn open_entities(&mut self, pos: ChunkPos) {
        if self.full(pos).is_some_and(|c| c.entities.is_some()) {
            self.arrived.entities.push(pos);
        }
    }

    /// The chunks whose entities have still to be taken up, each with them.
    pub(crate) fn take_arrived(&mut self) -> Vec<(ChunkPos, Vec<SavedEntity>)> {
        std::mem::take(&mut self.arrived.entities)
            .into_iter()
            .filter_map(|p| Some((p, self.full(p)?.entities.clone()?.into_inner())))
            .collect()
    }

    /// The chunks that have entities in the running world, or had them since they loaded.
    pub(crate) fn populated(&self) -> impl Iterator<Item = ChunkPos> {
        self.populated.keys().copied()
    }

    pub(crate) fn is_populated(&self, pos: ChunkPos) -> bool {
        self.populated.contains_key(&pos)
    }

    /// Notes the stored entities of a chunk that the running world does not run; they are
    /// saved with it as they are.
    pub(crate) fn keep_entities(&mut self, pos: ChunkPos, dormant: Vec<SavedEntity>) {
        self.populated.insert(pos, dormant);
    }

    /// The stored entities of a chunk that the running world does not run.
    pub(crate) fn dormant(&self, pos: ChunkPos) -> &[SavedEntity] {
        self.populated.get(&pos).map_or(&[], Vec::as_slice)
    }

    /// Adds one to them, in a chunk that is loaded.
    pub(crate) fn add_dormant(&mut self, pos: ChunkPos, entity: SavedEntity) {
        self.populated.entry(pos).or_default().push(entity);
        self.touch(pos);
    }

    /// Takes away those of them that `keep` does not.
    pub(crate) fn retain_dormant(&mut self, pos: ChunkPos, keep: impl Fn(&SavedEntity) -> bool) {
        let Some(dormant) = self.populated.get_mut(&pos) else {
            return;
        };
        let before = dormant.len();
        dormant.retain(keep);
        if dormant.len() < before {
            self.touch(pos);
        }
    }

    /// Writes the entities that a chunk has now into it, and marks it changed if they differ.
    /// A chunk that has not reached `full` keeps what storage gave it.
    pub(crate) fn stow_entities(&mut self, pos: ChunkPos, live: Vec<SavedEntity>) {
        let mut now = self.populated.get(&pos).cloned().unwrap_or_default();
        now.extend(live);
        let Some(entry) = self.entries.get_mut(&pos).filter(|e| e.reported) else {
            return;
        };
        let Some(chunk) = entry.chunk.as_mut() else {
            return;
        };
        self.populated.entry(pos).or_default();
        let same = match &chunk.entities {
            Some(old) => **old == now,
            None => now.is_empty(),
        };
        if !same {
            Arc::make_mut(chunk).entities = Some(now.into());
            self.touch(pos);
        }
    }

    /// Whether the coming save or unload needs the entities of the chunks to be up to date.
    pub(crate) fn saves_now(&self) -> bool {
        let every = self.settings.save_interval;
        !self.never_saves()
            && self.providers.storage.is_some()
            && self.autosave
            && every > 0
            && self.tick.is_multiple_of(every)
    }
}
