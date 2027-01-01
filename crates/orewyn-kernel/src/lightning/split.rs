//! How the lightning splits by world.

use super::Lightning;
use crate::kernel::split::{Part, Split, rows};

impl Split for Lightning {
    fn split(&mut self, part: &Part) -> Self {
        let Self {
            bolts,
            traps,
            made,
            asked,
            offered,
        } = self;
        Self {
            bolts: bolts.split(part),
            traps: traps.split(part),
            made: made.split(part),
            asked: rows(asked, |a| part.has_world(&a.world)),
            offered: rows(offered, |a| part.has_world(&a.world)),
        }
    }

    fn join(&mut self, other: Self) {
        let Self {
            bolts,
            traps,
            made,
            asked,
            offered,
        } = other;
        self.bolts.join(bolts);
        self.traps.join(traps);
        self.made.join(made);
        self.asked.extend(asked);
        self.offered.extend(offered);
    }
}
