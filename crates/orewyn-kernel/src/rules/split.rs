//! How the game rules split by world.

use super::WorldRules;
use crate::kernel::split::{Part, Split, give_back, lend};

impl Split for WorldRules {
    fn split(&mut self, part: &Part) -> Self {
        let Self(rules, difficulties, told) = self;
        Self(
            lend(rules, &part.saves.rules),
            difficulties.split(part),
            told.split(part),
        )
    }

    fn join(&mut self, other: Self) {
        let Self(rules, difficulties, told) = other;
        give_back(&mut self.0, rules);
        self.1.join(difficulties);
        self.2.join(told);
    }
}
