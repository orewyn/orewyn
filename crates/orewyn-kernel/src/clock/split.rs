//! How the clocks split by world.

use super::Clocks;
use crate::kernel::split::{Part, Split, give_back, lend};

impl Split for Clocks {
    fn split(&mut self, part: &Part) -> Self {
        let Self { times, shown, ran } = self;
        Self {
            times: lend(times, &part.saves.clocks),
            shown: shown.split(part),
            ran: lend(ran, &part.saves.clocks),
        }
    }

    fn join(&mut self, other: Self) {
        let Self { times, shown, ran } = other;
        give_back(&mut self.times, times);
        self.shown.join(shown);
        give_back(&mut self.ran, ran);
    }
}
