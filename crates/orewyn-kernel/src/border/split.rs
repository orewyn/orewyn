//! How the world borders split by world.

use std::collections::BTreeSet;

use super::Borders;
use crate::kernel::split::{Part, Split, give_back, lend};

impl Split for Borders {
    fn split(&mut self, part: &Part) -> Self {
        let Self {
            all,
            // Of the tick thread: only `tick_borders` and a change write it.
            moved: _moved,
            shown,
        } = self;
        Self {
            all: lend(all, &part.saves.borders),
            moved: BTreeSet::new(),
            shown: shown.split(part),
        }
    }

    fn join(&mut self, other: Self) {
        let Self { all, moved, shown } = other;
        give_back(&mut self.all, all);
        self.moved.extend(moved);
        self.shown.join(shown);
    }
}
