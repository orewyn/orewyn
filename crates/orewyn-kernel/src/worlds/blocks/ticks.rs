//! `host:blocks/read.ticks` and `host:blocks/write.schedule-ticks`: the scheduled ticks that
//! wait ([ADR-0782](../../../../../docs/adr/ADR-0782-plugins-read-and-schedule-ticks.md)).

use std::sync::Arc;

use orewyn_contracts::contracts::Handle;
use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::ticks::{SavedTick, TickPriority};

use super::super::{Op, Sender, Worlds};
use crate::kernel::{AskedTick, Deed};

/// The most ticks that one read answers: 4 MiB of them.
const MAX_READ: usize = (4 << 20) / 24;

/// One tick that waits in a loaded chunk.
#[derive(Debug, Clone, Copy)]
pub(crate) struct PublishedTick {
    pub pos: Pos,
    /// The tick of blocks at which it is due.
    pub due: i64,
    pub priority: TickPriority,
    /// The order in which it was added.
    pub order: i64,
    pub fluid: bool,
}

/// The ticks that wait in the loaded chunks of one world.
#[derive(Debug, Clone, Default)]
pub(crate) struct Waiting {
    /// The tick of blocks that ran last.
    pub now: i64,
    /// Only the chunks that have ticks.
    pub chunks: imbl::OrdMap<ChunkPos, Arc<[PublishedTick]>>,
}

/// A tick in the order that it runs: blocks before fluids, then when it is due, its priority
/// and when it was added.
type Ordered = (bool, i64, TickPriority, i64, Pos);

impl Worlds {
    /// Says that a plugin imports `ticks`, so that the kernel publishes them from now on.
    pub fn want_ticks(&self) {
        self.ticks.want();
    }

    pub(crate) fn wants_ticks(&self) -> bool {
        self.ticks.is_wanted()
    }

    /// Lets `change` bring what plugins read of the ticks up to date. A view is only made
    /// again when something changed.
    pub(crate) fn publish_waiting(
        &self,
        change: impl FnOnce(&mut std::collections::BTreeMap<String, Waiting>),
    ) {
        if let Ok(mut held) = self.ticks.of.write() {
            change(&mut held);
        }
    }

    /// The ticks of these chunks, packed as `host:blocks/read.ticks` answers them.
    ///
    /// # Errors
    ///
    /// When the answer would pass 4 MiB.
    pub fn ticks_in(&self, world: &str, columns: &[[i32; 2]]) -> Result<Vec<u8>, String> {
        let waiting = self.ticks.of.read().map_err(|_| super::super::lock_err())?;
        let waiting = waiting.get(world);
        let loaded = self.chunks.read().map_err(|_| super::super::lock_err())?;
        let loaded = loaded.get(world);
        let mut out: Vec<Ordered> = Vec::new();
        for &[x, z] in columns {
            let pos = ChunkPos { x, z };
            if loaded.is_some_and(|w| w.contains_key(&pos)) {
                let now = waiting.map_or(0, |w| w.now);
                let ticks = waiting.and_then(|w| w.chunks.get(&pos));
                out.extend(ticks.into_iter().flat_map(|t| t.iter()).map(|t| {
                    let delay = t.due.saturating_sub(now).max(0);
                    (t.fluid, delay, t.priority, t.order, t.pos)
                }));
            } else {
                // A fetched chunk holds its ticks as they were saved.
                self.with_chunk(world, pos, |c| {
                    stored(&mut out, false, &c.ticks.blocks);
                    stored(&mut out, true, &c.ticks.fluids);
                    Some(())
                });
            }
            if out.len() > MAX_READ {
                return Err("over 4 MiB of ticks; ask for fewer chunks".to_owned());
            }
        }
        out.sort_unstable();
        Ok(out.into_iter().flat_map(packed).collect())
    }

    /// Asks to schedule ticks at the end of the tick. Each counts as one block of the
    /// plugin's share.
    ///
    /// # Errors
    ///
    /// A handle that is no world, or more than a plugin may write in one tick.
    pub fn schedule_ticks(
        &self,
        by: &Sender<'_>,
        world: Handle,
        ticks: Vec<AskedTick>,
    ) -> Result<(), String> {
        let world = self.known(world)?;
        // `self` is the view that the plugin reads.
        let read_at = self
            .ticks
            .of
            .read()
            .ok()
            .and_then(|w| Some(w.get(&world)?.now));
        let count = ticks.len();
        self.push_write(by, count, Op::Cause(world, Deed::Schedule(read_at, ticks)))
    }
}

fn stored(out: &mut Vec<Ordered>, fluid: bool, ticks: &[SavedTick]) {
    out.extend((0..).zip(ticks).map(|(order, t)| {
        let delay = i64::from(t.delay.max(0));
        (fluid, delay, t.priority, order, [t.pos.x, t.pos.y, t.pos.z])
    }));
}

/// x, y, z and the delay, the priority and whether it is of a fluid, 4 bytes each.
fn packed((fluid, delay, priority, _, pos): Ordered) -> impl Iterator<Item = u8> {
    let delay = u32::try_from(delay).unwrap_or(u32::MAX);
    let [x, y, z] = pos;
    [
        x,
        y,
        z,
        delay.cast_signed(),
        i32::from(priority.value()),
        i32::from(fluid),
    ]
    .into_iter()
    .flat_map(i32::to_le_bytes)
}
