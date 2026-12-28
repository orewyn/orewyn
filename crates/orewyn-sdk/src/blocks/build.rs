//! Large builds: blocks and block entities over as many ticks as they take.

use alloc::collections::VecDeque;
use alloc::format;
use alloc::vec::Vec;

use orewyn_shared::world::BlockPos;

use super::calls::block_bytes;
use super::restore::Restore;
use super::ticks::{ScheduledTick, tick_bytes};
use super::{BlockEntity, BlockState};
use crate::ctx::Ctx;
use crate::error::Error;
use crate::handles::WorldHandle;
use crate::world::host::blocks::write;

/// The blocks of one tick: half of what the host takes, so that the plugin's own writes fit.
const BLOCKS_A_TICK: usize = 16_384;
/// The bytes of block entities of one tick, half of what the host takes.
const BYTES_A_TICK: usize = 2 << 20;
/// The number of ticks in a row that refuse a build before the build is dropped.
const REFUSALS: u8 = 100;

/// A build that still has something to write.
// ponytail: a reload or a trap forgets the builds that wait. Upgrade path: save them with the
// plugin's state.
#[derive(Debug)]
pub(crate) struct Job {
    world: WorldHandle,
    blocks: Vec<(BlockPos, BlockState)>,
    /// How many of `blocks` are written.
    done: usize,
    entities: VecDeque<BlockEntity>,
    /// Ticks that are scheduled after the blocks and block entities.
    ticks: VecDeque<ScheduledTick>,
    /// Entities that are placed after the blocks and block entities.
    restore: Option<Restore>,
    updates: bool,
    refused: u8,
}

/// Block entities as the host takes them.
fn entity_bytes<'a>(entities: impl Iterator<Item = &'a BlockEntity>) -> Vec<u8> {
    let mut out = Vec::new();
    for e in entities {
        out.extend(<[i32; 3]>::from(e.at).iter().flat_map(|v| v.to_le_bytes()));
        out.extend(u32::try_from(e.nbt.len()).unwrap_or(u32::MAX).to_le_bytes());
        out.extend(&e.nbt);
    }
    out
}

impl Job {
    /// A job that only places entities.
    pub(super) fn restoring(world: WorldHandle, restore: Restore) -> Self {
        Self {
            world,
            blocks: Vec::new(),
            done: 0,
            entities: VecDeque::new(),
            ticks: VecDeque::new(),
            restore: Some(restore),
            updates: false,
            refused: 0,
        }
    }

    /// A job that only schedules ticks.
    pub(super) fn scheduling(world: WorldHandle, ticks: Vec<ScheduledTick>) -> Self {
        Self {
            world,
            blocks: Vec::new(),
            done: 0,
            entities: VecDeque::new(),
            ticks: ticks.into(),
            restore: None,
            updates: false,
            refused: 0,
        }
    }

    /// Writes the next part. Entities follow the last blocks, so their blocks are there.
    fn step(&mut self) -> Result<(), Error> {
        let end = self.blocks.len().min(self.done + BLOCKS_A_TICK);
        let part = self.blocks.get(self.done..end).unwrap_or_default();
        if !part.is_empty() {
            write::set(self.world.to_wit(), &block_bytes(part), self.updates)?;
            self.done = end;
        }
        if self.done < self.blocks.len() {
            return Ok(());
        }
        let mut bytes = 0;
        let count = self
            .entities
            .iter()
            .take_while(|e| {
                bytes += e.nbt.len();
                bytes <= BYTES_A_TICK
            })
            .count()
            .max(1)
            .min(self.entities.len());
        if count > 0 {
            let part = entity_bytes(self.entities.iter().take(count));
            write::set_block_entities(self.world.to_wit(), &part)?;
            self.entities.drain(..count);
        }
        let count = self.ticks.len().min(BLOCKS_A_TICK);
        if self.entities.is_empty() && count > 0 {
            let part = tick_bytes(self.ticks.iter().take(count));
            write::schedule_ticks(self.world.to_wit(), &part)?;
            self.ticks.drain(..count);
        }
        if self.entities.is_empty()
            && let Some(restore) = &mut self.restore
        {
            restore.step(self.world)?;
        }
        Ok(())
    }

    fn is_done(&self) -> bool {
        self.left() == 0
    }

    fn left(&self) -> usize {
        let restore = self.restore.as_ref().map_or(0, Restore::left);
        self.blocks.len() - self.done + self.entities.len() + self.ticks.len() + restore
    }
}

impl Ctx {
    /// Sets blocks and then block entities, however many there are, in the order given. It sets
    /// the first 16384 blocks at the end of this tick and the rest in the ticks after it. Builds
    /// queue behind each other. A reload forgets what still waits. Needs `host:blocks/write`.
    ///
    /// # Errors
    ///
    /// When nothing else waits and the host refuses the first part. The cause can be a stale
    /// world handle, a state that does not exist or a block entity without `id`. It can also be
    /// a used-up limit for this tick or a missing permission. Nothing is queued then. A part that
    /// is refused later is tried again, and after 100 ticks the build is dropped with a warning.
    pub fn build(
        &mut self,
        world: WorldHandle,
        blocks: Vec<(impl Into<BlockPos> + Copy, BlockState)>,
        block_entities: Vec<BlockEntity>,
        updates: bool,
    ) -> Result<(), Error> {
        let blocks = blocks.into_iter().map(|(at, s)| (at.into(), s)).collect();
        self.queue(Job {
            world,
            blocks,
            done: 0,
            entities: block_entities.into(),
            ticks: VecDeque::new(),
            restore: None,
            updates,
            refused: 0,
        })
    }

    /// Writes the first part of a job when nothing waits, and queues the rest.
    pub(super) fn queue(&mut self, mut job: Job) -> Result<(), Error> {
        if self.builds.is_empty() {
            job.step()?;
        }
        if !job.is_done() {
            self.builds.push_back(job);
            self.advance_builds = Some(Self::advance_builds);
            write::wake()?;
        }
        Ok(())
    }

    /// Sets one state at every position of a list, such as the blocks of a shape. It takes as
    /// many ticks as it needs, as [`Ctx::build`] does.
    ///
    /// # Errors
    ///
    /// As [`Ctx::build`].
    pub fn fill(
        &mut self,
        world: WorldHandle,
        positions: &[BlockPos],
        state: BlockState,
        updates: bool,
    ) -> Result<(), Error> {
        let blocks = positions.iter().map(|&p| (p, state)).collect();
        self.build(world, blocks, Vec::new(), updates)
    }

    /// The blocks, block entities, ticks and entities of builds that still wait to be written.
    #[must_use]
    pub fn building(&self) -> usize {
        self.builds.iter().map(Job::left).sum()
    }

    /// Sets block entities of loaded chunks at the end of the tick, after the blocks set
    /// before them. Each NBT compound names its type in `id`, as
    /// [`Ctx::block_entities`] answers them. At most 4 MiB per plugin and tick.
    ///
    /// # Errors
    ///
    /// When the world handle is stale, a compound is bad, the limit is passed or the
    /// permission is missing.
    pub fn set_block_entities(
        &mut self,
        world: WorldHandle,
        block_entities: &[BlockEntity],
    ) -> Result<(), Error> {
        let bytes = entity_bytes(block_entities.iter());
        Ok(write::set_block_entities(world.to_wit(), &bytes)?)
    }

    /// Writes the next part of the oldest build, when the host wakes the copy.
    fn advance_builds(&mut self) {
        let Some(mut job) = self.builds.pop_front() else {
            return;
        };
        let keep = match job.step() {
            Ok(()) => {
                job.refused = 0;
                !job.is_done()
            }
            Err(why) => {
                job.refused += 1;
                let keep = job.refused < REFUSALS;
                if !keep {
                    self.warn(format!("a build was dropped, {} left: {why}", job.left()));
                }
                keep
            }
        };
        if keep {
            self.builds.push_front(job);
        }
        if !self.builds.is_empty()
            && let Err(why) = write::wake()
        {
            self.warn(format!("a build stalls: {why}"));
        }
    }
}
