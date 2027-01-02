//! How the stocks and the waiting changes split by world.

use super::Staged;
use crate::kernel::split::{Part, Split};

impl Split for Staged {
    fn split(&mut self, part: &Part) -> Self {
        let Self {
            worlds,
            order,
            base,
            high,
            past,
            called,
        } = self;
        // A part numbers what it spawns past its stock from the place of its world among
        // all of them, so it gets the whole order and what was taken so far.
        Self {
            worlds: worlds.split(part),
            order: order.clone(),
            base: *base,
            high: *high,
            past: past.clone(),
            called: *called,
        }
    }

    fn join(&mut self, other: Self) {
        let Self {
            worlds,
            order: _order,
            base: _base,
            high,
            past,
            called,
        } = other;
        self.worlds.join(worlds);
        self.high = self.high.max(high);
        self.called |= called;
        self.past.resize(self.past.len().max(past.len()), 0);
        for (mine, theirs) in self.past.iter_mut().zip(past) {
            *mine = (*mine).max(theirs);
        }
    }
}
