//! The recent toggles of redstone torches, for burnout.

use alloc::collections::{BTreeMap, VecDeque};

use crate::world::BlockPos;
use crate::world::prelude::*;

/// Toggles of this age or younger count, in ticks.
const WINDOW: u64 = 60;
/// This many toggles of one torch inside the window burn it out.
const LIMIT: u32 = 8;

/// The torch history of one world or region. A region merge appends the other history; it is
/// not saved, as in vanilla. Each entry expires after 60 ticks, so it is bounded by the number
/// of torch ticks in that time.
#[derive(Debug, Clone, Default)]
pub struct TorchToggles {
    order: VecDeque<(BlockPos, u64)>,
    count: BTreeMap<BlockPos, u32>,
}

impl TorchToggles {
    /// Drops the toggles that are older than the window.
    pub fn expire(&mut self, now: u64) {
        while let Some(&(pos, when)) = self.order.front() {
            if now.saturating_sub(when) <= WINDOW {
                return;
            }
            self.order.pop_front();
            if let Some(n) = self.count.get_mut(&pos) {
                *n -= 1;
                if *n == 0 {
                    self.count.remove(&pos);
                }
            }
        }
    }

    /// Records a toggle.
    pub fn record(&mut self, pos: BlockPos, now: u64) {
        self.order.push_back((pos, now));
        *self.count.entry(pos).or_default() += 1;
    }

    /// Whether the torch at `pos` toggled too often inside the window.
    #[must_use]
    pub fn too_frequent(&self, pos: BlockPos) -> bool {
        self.count.get(&pos).is_some_and(|n| *n >= LIMIT)
    }

    /// Takes the history of another region, keeping the order of time.
    pub fn merge(&mut self, other: Self) {
        let mut all: Vec<_> = self.order.drain(..).chain(other.order).collect();
        all.sort_by_key(|(pos, when)| (*when, *pos));
        for (pos, n) in other.count {
            *self.count.entry(pos).or_default() += n;
        }
        self.order = all.into();
    }
}
