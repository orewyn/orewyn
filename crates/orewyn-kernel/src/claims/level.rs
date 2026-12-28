//! The blocks of one world, for the calls of a plugin that claims blocks: the world's chunks
//! move into the call, so that what the plugin sets applies at once, and come back after it.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, PoisonError};

use orewyn_shared::world::behaviour::{Flags, Pos};
use orewyn_shared::world::loot::LootBook;
use orewyn_shared::world::palette::PalettedContainer;
use orewyn_shared::world::{ChunkPos, packed};

use crate::kernel::blocks::write::{Changed, Editor};
use crate::kernel::chunks::WorldChunks;
use crate::kernel::inventory::{Furnaces, Stands};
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

/// The blocks of one world as they are lent to a call, which the tick and the thread of the
/// plugin share. Each use locks them for its own length only.
#[derive(Clone, Default)]
pub struct Lent(Arc<Mutex<Option<Box<Level>>>>);

impl Lent {
    pub(crate) fn new(level: Box<Level>) -> Self {
        Self(Arc::new(Mutex::new(Some(level))))
    }

    /// Does `use_it` with the blocks.
    ///
    /// # Errors
    ///
    /// The tick has taken the blocks back, or what `use_it` says.
    pub fn with<T>(
        &self,
        use_it: impl FnOnce(&mut Level) -> Result<T, String>,
    ) -> Result<T, String> {
        let mut level = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        use_it(level.as_deref_mut().ok_or("the call is over")?)
    }

    /// Takes the blocks back; every later use fails.
    pub(crate) fn take(&self) -> Option<Box<Level>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).take()
    }
}

/// What the containers of a world need beside its chunks, lent for the call.
pub(crate) struct Stock {
    pub(crate) world: String,
    pub(crate) furnaces: Furnaces,
    pub(crate) stands: Stands,
    /// The loot tables, where containers still get loot.
    pub(crate) loot: Option<Arc<dyn LootBook>>,
    /// Whether the call may write containers. A question of a station may not: it is asked
    /// while the core works on the same containers.
    pub(crate) writes: bool,
    /// The containers that the call wrote.
    pub(crate) written: BTreeSet<Pos>,
}

/// The blocks of one world while a plugin is called.
pub struct Level {
    world: Handle,
    pub(super) stock: Stock,
    pub(super) chunks: WorldChunks,
    pub(super) changed: Changed,
    pub(super) held: Held,
    sets: u32,
    /// Where a block entity was written, whose viewers are told after the call.
    pub(super) written: BTreeSet<Pos>,
    /// The bytes of the block entities that the call wrote.
    pub(super) written_bytes: usize,
    /// The bytes of carried block entities that left moving blocks in the call, which the
    /// plugin writes back for free.
    pub(super) freed_bytes: usize,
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
        stock: Stock,
    ) -> Self {
        if held.sections.len() > PRUNE_AT {
            held.sections.retain(|&s, _| blocks(&chunks, s).is_some());
        }
        Self {
            world,
            stock,
            chunks,
            changed,
            held,
            sets: 0,
            written: BTreeSet::new(),
            written_bytes: 0,
            freed_bytes: 0,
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

    /// Counts a write towards the limit of the call.
    pub(super) fn count(&mut self) -> Result<(), String> {
        self.sets = self.sets.saturating_add(1);
        if self.sets > MAX_SETS {
            return Err(format!("at most {MAX_SETS} blocks in one call"));
        }
        Ok(())
    }

    /// Runs what can change blocks, and gives the sections whose copies are stale because of it.
    /// The plugin applies `own` to its copy itself.
    pub(super) fn journaled(
        &mut self,
        mut own: Option<(Pos, u32)>,
        run: impl FnOnce(&mut Editor<'_>) -> Result<(), String>,
    ) -> Result<Vec<u64>, String> {
        self.chunks.journal = Some(Vec::new());
        let done = run(&mut Editor::new(&mut self.chunks, &mut self.changed));
        let journal = self.chunks.journal.take().unwrap_or_default();
        done?;
        let outdated: BTreeSet<u64> = journal
            .into_iter()
            .filter(|&change| own.take_if(|o| *o == change).is_none())
            .map(|(p, _)| packed::section_of(p))
            .filter(|s| self.held.sections.contains_key(s))
            .collect();
        Ok(outdated.into_iter().collect())
    }

    /// An error for a state that does not exist.
    pub(super) fn known(&self, state: u32) -> Result<(), String> {
        let count = self
            .chunks
            .registry()
            .map_or(0, orewyn_shared::world::BlockRegistry::state_count);
        if usize::try_from(state).map_or(true, |s| s >= count) {
            return Err(format!("no block state has the ID {state}"));
        }
        Ok(())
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
        self.journaled(None, |editor| {
            editor.destroy(packed::block_at(at));
            Ok(())
        })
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
        let outdated = self.journaled(Some((pos, state)), |editor| {
            editor.hear(pos, state, None);
            let done = editor.change(pos, state, flags);
            done.then_some(())
                .ok_or_else(|| "the block is not loaded".to_owned())
        })?;
        // The plugin applies its own write to its copy, so a current copy stays current.
        if current && let Some((_, copy)) = self.held.sections.get_mut(&section) {
            copy.set(packed::index(pos), state);
        }
        Ok(outdated)
    }
}
