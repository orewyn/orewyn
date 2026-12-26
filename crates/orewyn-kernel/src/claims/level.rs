//! The blocks of one world, for the calls of a plugin that claims blocks: the world's chunks
//! move into the call, so that what the plugin sets applies at once, and come back after it.

use std::collections::{BTreeMap, BTreeSet};

use orewyn_shared::world::behaviour::{BlockView, Flags, Pos};
use orewyn_shared::world::palette::PalettedContainer;
use orewyn_shared::world::ticks::Cause;
use orewyn_shared::world::{ChunkPos, packed};

use crate::kernel::blocks::write::{Changed, Editor};
use crate::kernel::chunks::WorldChunks;
use orewyn_contracts::contracts::Handle;

/// The most blocks that a plugin sets in one call, as for `host:blocks/write` in a tick.
const MAX_SETS: u32 = 32_768;

/// The most sections that are remembered before those of unloaded chunks are dropped.
const PRUNE_AT: usize = 4096;

/// What a plugin holds of one section: its version, and the blocks as of that version.
type Copy = (u64, PalettedContainer);

/// The sections that a plugin holds copies of in one world.
#[derive(Debug, Default)]
pub(crate) struct Held {
    version: u64,
    sections: BTreeMap<u64, Copy>,
}

/// The blocks of one world while a plugin is called.
pub struct Level {
    world: Handle,
    pub(super) chunks: WorldChunks,
    pub(super) changed: Changed,
    pub(super) held: Held,
    sets: u32,
}

/// The blocks of a section of a loaded chunk.
fn blocks(chunks: &WorldChunks, section: u64) -> Option<PalettedContainer> {
    let [x, y, z] = packed::section_at(section);
    let chunk = chunks.full(ChunkPos { x, z })?;
    let at = usize::try_from(y.checked_sub(chunk.dimension.min_y >> 4)?).ok()?;
    chunk.sections.get(at).map(|s| s.blocks.clone())
}

impl Level {
    pub(super) fn new(
        world: Handle,
        chunks: WorldChunks,
        changed: Changed,
        mut held: Held,
    ) -> Self {
        if held.sections.len() > PRUNE_AT {
            held.sections.retain(|&s, _| blocks(&chunks, s).is_some());
        }
        Self {
            world,
            chunks,
            changed,
            held,
            sets: 0,
        }
    }

    /// The handle of the world.
    #[must_use]
    pub const fn world(&self) -> Handle {
        self.world
    }

    pub(super) fn check(&self, world: Handle) -> Result<(), String> {
        if world == self.world {
            Ok(())
        } else {
            Err("the call is for another world".to_owned())
        }
    }

    /// The version and the words of a section, or `None` while the copy of `version` is
    /// current.
    ///
    /// # Errors
    ///
    /// Another world than the call's, or a section that is not loaded.
    pub fn section(
        &mut self,
        world: Handle,
        at: u64,
        version: u64,
    ) -> Result<Option<(u64, Vec<u64>)>, String> {
        self.check(world)?;
        let now = blocks(&self.chunks, at).ok_or("the section is not loaded")?;
        let held = self.held.sections.get(&at);
        if held.is_some_and(|(v, copy)| *v == version && *copy == now) {
            return Ok(None);
        }
        self.held.version = self.held.version.wrapping_add(1);
        let version = self.held.version;
        let words = packed::section_words(&now);
        self.held.sections.insert(at, (version, now));
        Ok(Some((version, words)))
    }

    fn count(&mut self) -> Result<(), String> {
        self.sets = self.sets.saturating_add(1);
        if self.sets > MAX_SETS {
            return Err(format!("at most {MAX_SETS} blocks in one call"));
        }
        Ok(())
    }

    fn known(&self, state: u32) -> Result<(), String> {
        let count = self
            .chunks
            .registry()
            .map_or(0, orewyn_shared::world::BlockRegistry::state_count);
        if usize::try_from(state).map_or(true, |s| s >= count) {
            return Err(format!("no block state has the ID {state}"));
        }
        Ok(())
    }

    /// Runs `write` and gives what it changed.
    fn written<T>(&mut self, write: impl FnOnce(&mut Editor<'_>) -> T) -> (T, Vec<(Pos, u32)>) {
        self.chunks.journal = Some(Vec::new());
        let done = write(&mut Editor::new(&mut self.chunks, &mut self.changed));
        (done, self.chunks.journal.take().unwrap_or_default())
    }

    /// The sections of `changes` that the plugin holds copies of.
    fn outdated(&self, changes: impl IntoIterator<Item = (Pos, u32)>) -> Vec<u64> {
        let sections: BTreeSet<u64> = changes
            .into_iter()
            .map(|(p, _)| packed::section_of(p))
            .filter(|s| self.held.sections.contains_key(s))
            .collect();
        sections.into_iter().collect()
    }

    /// Breaks a block, which drops its loot and tells the neighbours, and gives the sections
    /// whose copies are stale because of it.
    ///
    /// # Errors
    ///
    /// Another world than the call's, or more than 32,768 blocks in one call.
    pub fn destroy(&mut self, world: Handle, at: u64) -> Result<Vec<u64>, String> {
        self.check(world)?;
        self.count()?;
        let ((), journal) = self.written(|editor| {
            editor.destroy(packed::block_at(at));
        });
        Ok(self.outdated(journal))
    }

    /// Changes blocks for `cause`, which raises its event. Gives the stale sections, or
    /// `None` while the change waits for the plugins that watch the event.
    ///
    /// # Errors
    ///
    /// Another world than the call's, no block, a state that does not exist, a block where no
    /// chunk is loaded, or more than 32,768 blocks in one call.
    pub fn change(
        &mut self,
        world: Handle,
        from: u64,
        cause: Cause,
        blocks: &[(u64, u32)],
    ) -> Result<Option<Vec<u64>>, String> {
        self.check(world)?;
        if blocks.is_empty() {
            return Err("a change needs a block".to_owned());
        }
        let mut changes = Vec::with_capacity(blocks.len());
        for &(at, state) in blocks {
            self.count()?;
            self.known(state)?;
            let pos = packed::block_at(at);
            if BlockView::state(&self.chunks, pos).is_none() {
                return Err("the block is not loaded".to_owned());
            }
            changes.push((pos, state));
        }
        let from = packed::block_at(from);
        let (applied, journal) = self.written(|editor| editor.caused(from, cause, changes));
        Ok(applied.then(|| self.outdated(journal)))
    }

    /// Sets a block as vanilla does with these update flags, and gives the sections whose copies
    /// are stale because of what else changed.
    ///
    /// # Errors
    ///
    /// Another world than the call's, a state that does not exist, a block where no chunk is
    /// loaded, or more than 32,768 blocks in one call.
    pub fn set(
        &mut self,
        world: Handle,
        at: u64,
        state: u32,
        flags: u32,
    ) -> Result<Vec<u64>, String> {
        self.check(world)?;
        self.count()?;
        self.known(state)?;
        let pos = packed::block_at(at);
        let section = packed::section_of(pos);
        let current =
            self.held.sections.get(&section).is_some_and(|(_, copy)| {
                blocks(&self.chunks, section).is_some_and(|now| *copy == now)
            });
        let flags = Flags::new(u16::try_from(flags).map_err(|_| "no such flags")?);
        let (done, journal) = self.written(|editor| {
            editor.hear(pos, state, None);
            editor.change(pos, state, flags)
        });
        if !done {
            return Err("the block is not loaded".to_owned());
        }
        // The plugin applies its own write to its copy, so a current copy stays current.
        if current && let Some((_, copy)) = self.held.sections.get_mut(&section) {
            copy.set(packed::index(pos), state);
        }
        let mut own = Some((pos, state));
        let others = journal
            .into_iter()
            .filter(|&change| own.take_if(|o| *o == change).is_none());
        Ok(self.outdated(others))
    }
}
