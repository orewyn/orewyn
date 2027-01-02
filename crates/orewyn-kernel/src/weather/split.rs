//! How the weather splits by world.

use super::WorldWeather;
use crate::kernel::split::{Part, Split, give_back, lend};

impl Split for WorldWeather {
    fn split(&mut self, part: &Part) -> Self {
        let Self {
            saved,
            levels,
            lightning,
            shown,
        } = self;
        Self {
            saved: lend(saved, &part.saves.weather),
            levels: levels.split(part),
            lightning: lightning.split(part),
            shown: shown.split(part),
        }
    }

    fn join(&mut self, other: Self) {
        let Self {
            saved,
            levels,
            lightning,
            shown,
        } = other;
        give_back(&mut self.saved, saved);
        self.levels.join(levels);
        self.shown.join(shown);
        self.lightning.join(lightning);
    }
}
