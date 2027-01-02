//! The blocks of one world, for the calls of a plugin that claims blocks: the world's chunks
//! move into the call, so that what the plugin sets applies at once, and come back after it.

use std::collections::{BTreeMap, BTreeSet};

use orewyn_shared::world::behaviour::{Flags, Pos};
use orewyn_shared::world::packed;
use orewyn_shared::world::palette::PalettedContainer;

use super::build::KeepOut;
use super::spawns::Wild;
use crate::kernel::blocks::neighbors::NeighbourQueue;
use crate::kernel::blocks::paused::Frame;
use crate::kernel::blocks::write::Changed;
use crate::kernel::chunks::WorldChunks;
use crate::kernel::inventory::{Furnaces, Holding, Stands};
use crate::model::item::{ContainerData, ItemStack};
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
    pub(super) sections: BTreeMap<u64, Copy>,
}

/// The campfires with food on them.
pub(crate) type Campfires = BTreeMap<(String, Pos), ContainerData>;

/// What the containers of a world need beside its chunks, lent for the call.
pub(crate) struct Stock {
    pub(crate) world: String,
    pub(crate) furnaces: Furnaces,
    pub(crate) stands: Stands,
    /// Whether the call may write containers. A question of a station may not: it is asked
    /// while the core works on the same containers.
    pub(crate) writes: bool,
    /// The containers that the call wrote.
    pub(crate) written: BTreeSet<Pos>,
    /// The minecarts and chest boats whose slots the call read, and those that it wrote.
    pub(crate) vehicles_read: Vec<Holding>,
    pub(crate) vehicles_written: Vec<Holding>,
    /// What the call spawns and counts with.
    pub(crate) wild: Wild,
    pub(crate) campfires: Campfires,
    /// The jukeboxes whose disc the call changed.
    pub(crate) discs: BTreeSet<Pos>,
    /// The item that each composter of the call takes.
    pub(crate) fed: BTreeMap<Pos, ItemStack>,
    /// Whether the call is a `compost` hook.
    pub(crate) composting: bool,
    /// What the player of a `build` call may not change.
    pub(crate) keep_out: Option<KeepOut>,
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
    /// The number of the plugin that is called.
    pub(super) owner: u16,
    /// The neighbour updates, which a stopped change leaves for later.
    pub(super) queue: NeighbourQueue,
    /// The changes that stop at the hooks of the plugin, the newest last.
    pub(super) frames: Vec<Frame>,
    /// Whether the next change is the one of the newest frame.
    pub(super) hold: bool,
    /// What the call asked of the claims of other plugins.
    pub(super) wanted: Vec<super::asks::Wanted>,
    /// How many answers led to this call.
    pub(super) asking: u8,
}

/// The blocks of a section of a loaded chunk.
fn blocks(chunks: &WorldChunks, section: u64) -> Option<PalettedContainer> {
    let (column, y) = packed::section_at(section);
    let chunk = chunks.full(column)?;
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
        let limit = chunks.settings.max_chained_neighbor_updates;
        Self {
            owner: 0,
            queue: NeighbourQueue::new(limit),
            frames: Vec::new(),
            hold: false,
            wanted: Vec::new(),
            asking: 0,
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

    /// Breaks a block, which drops its loot and what it held and tells the neighbours, and
    /// gives the sections whose copies are stale because of it.
    ///
    /// # Errors
    ///
    /// Another world than the call's, or more than 32,768 blocks in one call.
    pub fn destroy(&mut self, world: Handle, at: u64) -> Result<Vec<u64>, String> {
        self.check(world)?;
        self.count()?;
        let pos = packed::block_at(at).into();
        self.take_out(pos)?;
        self.journaled(None, |editor| {
            editor.destroy(pos);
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
        let pos: Pos = packed::block_at(at).into();
        let section = packed::section_of(pos.into());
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
            copy.set(packed::index(pos.into()), state);
        }
        Ok(outdated)
    }
}
