//! The scheduled ticks of blocks and fluids that wait: reading them and scheduling them.

#[cfg(orewyn_worlds)]
use alloc::vec::Vec;

use crate::BlockPos;

/// A tick of a block or a fluid that waits, such as that of a repeater on its way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScheduledTick {
    /// Where it is.
    pub at: BlockPos,
    /// The ticks until it is due.
    pub delay: u32,
    /// Vanilla's priority from -3 to 3. Of the ticks that are due together, -3 runs first.
    pub priority: i32,
    /// Whether it is a tick of the fluid at the position, not of the block.
    pub fluid: bool,
}

/// Ticks as the host takes them.
#[cfg(orewyn_worlds)]
pub(super) fn tick_bytes<'a>(ticks: impl Iterator<Item = &'a ScheduledTick>) -> Vec<u8> {
    ticks
        .flat_map(|t| {
            let [x, y, z] = <[i32; 3]>::from(t.at);
            let delay = t.delay.cast_signed();
            [x, y, z, delay, t.priority, i32::from(t.fluid)]
        })
        .flat_map(i32::to_le_bytes)
        .collect()
}

#[cfg(orewyn_worlds)]
mod calls {
    use alloc::vec::Vec;

    use super::ScheduledTick;
    use crate::ChunkPos;
    use crate::blocks::build::Job;
    use crate::blocks::fetch::calls::columns;
    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::handles::WorldHandle;
    use crate::world::host::blocks::read;

    fn ticks(bytes: &[u8]) -> Vec<ScheduledTick> {
        let (ticks, _) = bytes.as_chunks::<24>();
        ticks
            .iter()
            .map(|tick| {
                let (words, _) = tick.as_chunks::<4>();
                let word = |i: usize| words.get(i).copied().unwrap_or_default();
                ScheduledTick {
                    at: [0, 1, 2].map(|i| i32::from_le_bytes(word(i))).into(),
                    delay: u32::from_le_bytes(word(3)),
                    priority: i32::from_le_bytes(word(4)),
                    fluid: u32::from_le_bytes(word(5)) != 0,
                }
            })
            .collect()
    }

    impl Ctx {
        /// The ticks of blocks and fluids that wait in chunks, by chunk position: those of
        /// blocks first, each kind in the order that it runs. A chunk that is neither loaded
        /// nor fetched adds none. Schedule them elsewhere with [`Ctx::schedule_ticks`].
        ///
        /// # Errors
        ///
        /// When there are over 4 MiB of them, the world handle is stale or the permission is
        /// missing.
        pub fn scheduled_ticks(
            &self,
            world: WorldHandle,
            chunks: &[impl Into<ChunkPos> + Copy],
        ) -> Result<Vec<ScheduledTick>, Error> {
            Ok(ticks(&read::ticks(world.to_wit(), &columns(chunks))?))
        }

        /// Schedules ticks at the end of the tick, after the blocks set before them and after
        /// the builds that still wait. A tick is for the block, or the fluid, that is then at
        /// the position, and one that already waits for it stays. So a plugin that copies
        /// blocks reads [`Ctx::scheduled_ticks`] of the source, moves each position and
        /// passes them here after the blocks. It takes as many ticks as it needs, as
        /// [`Ctx::build`] does. Needs `host:blocks/write`.
        ///
        /// A delay counts from the tick that this handler reads. So a tick that is read and
        /// scheduled elsewhere in one handler is due together with its source. Ticks that wait behind
        /// builds, or take more than one tick to write, count from the tick that writes them.
        /// The copy then acts as much later.
        ///
        /// # Errors
        ///
        /// As [`Ctx::build`].
        pub fn schedule_ticks(
            &mut self,
            world: WorldHandle,
            ticks: Vec<ScheduledTick>,
        ) -> Result<(), Error> {
            self.queue(Job::scheduling(world, ticks))
        }
    }
}
