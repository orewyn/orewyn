//! How the drops split by world.

use super::Drops;
use crate::kernel::split::{Part, Split, rows};

impl Split for Drops {
    fn split(&mut self, part: &Part) -> Self {
        let Self {
            made,
            collected,
            orb_after,
            spent,
        } = self;
        Self {
            made: made.split(part),
            collected: rows(collected, |c| part.has_world(&c.world)),
            orb_after: orb_after.split(part),
            spent: spent.split(part),
        }
    }

    fn join(&mut self, other: Self) {
        let Self {
            made,
            collected,
            orb_after,
            spent,
        } = other;
        self.made.join(made);
        self.collected.extend(collected);
        self.orb_after.join(orb_after);
        self.spent.join(spent);
    }
}
