//! The blocks of one world while the host calls a claim. It holds a copy of each section that
//! is read. Writes go to the copy and to the host.

use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use orewyn_shared::world::packed;

use super::BlockState;
use crate::BlockPos;
use crate::error::Error;
use crate::handles::WorldHandle;
use crate::inventory::Container;
use crate::items::{Item, packed as packed_items};
use crate::random::Random;
use crate::world::host::blocks::level as host;

/// The most sections that a world keeps copies of between calls, about 8 MiB.
const KEPT: usize = 1024;

/// One section that was read.
struct Section {
    /// The host's version of it. The version is 0 when the copy is stale.
    version: u64,
    words: Vec<u64>,
    /// The call that last asked the host whether it is current.
    checked: u64,
}

/// The copies that the plugin holds of one world, between calls.
#[derive(Default)]
pub struct Sections {
    call: u64,
    held: BTreeMap<u64, Section>,
}

impl Sections {
    /// Starts a call: each copy is asked about again before it is read.
    pub(crate) fn begin(&mut self) {
        self.call = self.call.wrapping_add(1);
        if self.held.len() > KEPT {
            let last = self.call - 1;
            self.held.retain(|_, s| s.checked == last);
        }
    }
}

/// The blocks of the world that a hook of a claimed block is called for. A read copies the
/// section of the block once. After that, it costs no call to the host. A set applies at once,
/// and the blocks of the core around it react before it returns.
///
/// ```ignore
/// #[orewyn::random_tick]
/// fn grow(&mut self, _ctx: &mut Ctx, level: &mut Level<'_>, at: BlockPos) {
///     if level.get(at) == Some(self.seedling) {
///         let _ = level.set(at, self.ripe);
///     }
/// }
/// ```
pub struct Level<'a> {
    pub(super) world: WorldHandle,
    seed: u64,
    sections: &'a mut Sections,
}

pub(super) fn words_of(at: BlockPos) -> [i32; 3] {
    [at.x, at.y, at.z]
}

impl<'a> Level<'a> {
    pub(crate) fn new(world: WorldHandle, seed: u64, sections: &'a mut Sections) -> Self {
        sections.begin();
        Self {
            world,
            seed,
            sections,
        }
    }

    /// The world of the blocks.
    #[must_use]
    pub const fn world(&self) -> WorldHandle {
        self.world
    }

    /// Random numbers for one block, the same for the same block in the same tick of the same
    /// world.
    #[must_use]
    pub fn random(&self, at: BlockPos) -> Random {
        Random::seeded(self.seed, packed::block(words_of(at)), 0)
    }

    /// The block at `at`, or `None` where no chunk is loaded.
    pub fn get(&mut self, at: BlockPos) -> Option<BlockState> {
        let pos = words_of(at);
        let section = packed::section_of(pos);
        let section = self.fresh(section)?;
        Some(BlockState(packed::state(
            &section.words,
            packed::index(pos),
        )))
    }

    /// The copy of a section, current as of this call.
    fn fresh(&mut self, at: u64) -> Option<&Section> {
        let call = self.sections.call;
        let held = self.sections.held.get(&at);
        let (version, checked) = held.map_or((0, 0), |s| (s.version, s.checked));
        if checked != call || version == 0 {
            match host::section(self.world.to_wit(), at, version) {
                Ok(Some(data)) => {
                    let section = Section {
                        version: data.version,
                        words: data.states,
                        checked: call,
                    };
                    self.sections.held.insert(at, section);
                }
                Ok(None) => self.sections.held.get_mut(&at)?.checked = call,
                Err(_) => {
                    self.sections.held.remove(&at);
                    return None;
                }
            }
        }
        self.sections.held.get(&at)
    }

    /// Sets the block at `at`, as vanilla does with updates of the neighbours and of the clients.
    ///
    /// # Errors
    ///
    /// Where no chunk is loaded, a state that does not exist, or more than 32,768 blocks in
    /// one call.
    pub fn set(&mut self, at: BlockPos, state: BlockState) -> Result<(), Error> {
        /// Vanilla's update flags: neighbours and clients.
        const UPDATE_ALL: u32 = 3;
        self.set_flagged(at, state, UPDATE_ALL)
    }

    /// Sets the block at `at` with vanilla's update flags. 3 updates neighbours and clients.
    /// 18 tells clients only, without shape updates. 64 says that a piston moved the block.
    ///
    /// # Errors
    ///
    /// As [`Self::set`].
    pub fn set_flagged(
        &mut self,
        at: BlockPos,
        state: BlockState,
        flags: u32,
    ) -> Result<(), Error> {
        let pos = words_of(at);
        let outdated = host::set(self.world.to_wit(), packed::block(pos), state.0, flags)?;
        if let Some(s) = self.sections.held.get_mut(&packed::section_of(pos)) {
            packed::set_state(&mut s.words, packed::index(pos), state.0);
        }
        self.stale(outdated);
        Ok(())
    }

    pub(super) fn stale(&mut self, sections: Vec<u64>) {
        for section in sections {
            if let Some(s) = self.sections.held.get_mut(&section) {
                s.version = 0;
            }
        }
    }

    /// Breaks the block at `at`, which drops its loot and what it held and tells the
    /// neighbours.
    ///
    /// # Errors
    ///
    /// Another world than the call's, or more than 32,768 blocks in one call.
    pub fn destroy(&mut self, at: BlockPos) -> Result<(), Error> {
        let outdated = host::destroy(self.world.to_wit(), packed::block(words_of(at)))?;
        self.stale(outdated);
        Ok(())
    }

    /// Schedules a tick for the block at `at`, `delay` ticks from now, with vanilla's
    /// priority from -3 (first) to 3. A second one for the same block is ignored.
    ///
    /// # Errors
    ///
    /// Where no chunk is loaded.
    pub fn schedule(&mut self, at: BlockPos, delay: u32, priority: i32) -> Result<(), Error> {
        let at = packed::block(words_of(at));
        host::schedule(self.world.to_wit(), at, delay, priority)?;
        Ok(())
    }

    /// Raises a block event of the block at `at`, which `#[orewyn::block_event]` gets.
    ///
    /// # Errors
    ///
    /// Where no chunk is loaded.
    pub fn event(&mut self, at: BlockPos, id: u8, param: u8) -> Result<(), Error> {
        host::event(self.world.to_wit(), packed::block(words_of(at)), id, param)?;
        Ok(())
    }

    /// What the container at `at` holds now, the writes of this call included.
    ///
    /// # Errors
    ///
    /// Where no chunk is loaded or the block holds no items, and without the permission
    /// `host:inventory/read`.
    pub fn container(&mut self, at: BlockPos) -> Result<Container, Error> {
        let bytes = host::container(self.world.to_wit(), packed::block(words_of(at)))?;
        Container::unpack(&bytes)
    }

    /// Sets slots of the container at `at`, 0 first. `None` empties a slot. It applies at
    /// once, in the order of the other writes, and comparators hear of it.
    ///
    /// # Errors
    ///
    /// As for [`Level::container`], with the permission `host:inventory/write`, and an item
    /// that does not exist or passes its limit, and in a question of a station.
    pub fn set_container(
        &mut self,
        at: BlockPos,
        slots: &[(u8, Option<&Item>)],
    ) -> Result<(), Error> {
        let items = packed_items(slots.iter().copied())?;
        let at = packed::block(words_of(at));
        host::set_container(self.world.to_wit(), at, &items)?;
        Ok(())
    }

    /// Plays a vanilla level event at `at`, such as 1505 for the particles of bone meal or
    /// 3003 for waxing.
    ///
    /// # Errors
    ///
    /// Another world than the call's.
    pub fn effect(&mut self, at: BlockPos, event: i32, data: i32) -> Result<(), Error> {
        host::effect(
            self.world.to_wit(),
            packed::block(words_of(at)),
            event,
            data,
        )?;
        Ok(())
    }
}
