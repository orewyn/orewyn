//! The blocks of one world while the host calls a claim. It holds a copy of each section that
//! is read. Writes go to the copy and to the host.

use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use orewyn_shared::world::packed;

use super::BlockState;
use crate::BlockPos;
use crate::error::Error;
use crate::handles::WorldHandle;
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

/// Why a block changes: the `orewyn:block/*` event that [`Level::change`] raises.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cause {
    /// `orewyn:block/grow`.
    Grow,
    /// `orewyn:block/spread`.
    Spread,
    /// `orewyn:block/burn`: TNT that burns is primed.
    Burn,
    /// `orewyn:block/ignite`.
    Ignite,
    /// `orewyn:block/fade`.
    Fade,
    /// `orewyn:block/form`.
    Form,
    /// `orewyn:block/decay`: the blocks go with their drops, whatever state is given.
    Decay,
}

impl Cause {
    const fn to_wit(self) -> host::Cause {
        match self {
            Self::Grow => host::Cause::Grow,
            Self::Spread => host::Cause::Spread,
            Self::Burn => host::Cause::Burn,
            Self::Ignite => host::Cause::Ignite,
            Self::Fade => host::Cause::Fade,
            Self::Form => host::Cause::Form,
            Self::Decay => host::Cause::Decay,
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
    world: WorldHandle,
    seed: u64,
    sections: &'a mut Sections,
}

fn words_of(at: BlockPos) -> [i32; 3] {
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
        let pos = words_of(at);
        let outdated = host::set(self.world.to_wit(), packed::block(pos), state.0, UPDATE_ALL)?;
        if let Some(s) = self.sections.held.get_mut(&packed::section_of(pos)) {
            packed::set_state(&mut s.words, packed::index(pos), state.0);
        }
        self.stale(outdated);
        Ok(())
    }

    /// Changes blocks for a cause, as the core's own rules do: it raises the cause's
    /// `orewyn:block/*` event, which names the block at `from` and the first of `blocks`, and
    /// which a plugin can cancel. True if the blocks are set now; false while a plugin watches
    /// the event, and then they are set in the next tick unless it cancels them.
    ///
    /// ```ignore
    /// #[orewyn::random_tick]
    /// fn grow(&mut self, _ctx: &mut Ctx, level: &mut Level<'_>, at: BlockPos) {
    ///     let _ = level.change(Cause::Grow, at, &[(at, self.ripe)]);
    /// }
    /// ```
    ///
    /// # Errors
    ///
    /// No block, where no chunk is loaded, a state that does not exist, or more than 32,768
    /// blocks in one call.
    pub fn change(
        &mut self,
        cause: Cause,
        from: BlockPos,
        blocks: &[(BlockPos, BlockState)],
    ) -> Result<bool, Error> {
        let list: Vec<(u64, u32)> = blocks
            .iter()
            .map(|&(at, state)| (packed::block(words_of(at)), state.0))
            .collect();
        let from = packed::block(words_of(from));
        let done = host::change(self.world.to_wit(), from, cause.to_wit(), &list)?;
        let applied = done.is_some();
        self.stale(done.unwrap_or_default());
        Ok(applied)
    }

    fn stale(&mut self, sections: Vec<u64>) {
        for section in sections {
            if let Some(s) = self.sections.held.get_mut(&section) {
                s.version = 0;
            }
        }
    }

    /// Breaks the block at `at`, which drops its loot and tells the neighbours.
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
