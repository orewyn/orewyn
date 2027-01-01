//! How the weather splits by world.

use super::WorldWeather;
use crate::kernel::lightning::Lightning;
use crate::kernel::split::{Part, Split, give_back, lend};

impl Split for WorldWeather {
    fn split(&mut self, part: &Part) -> Self {
        let Self {
            saved,
            levels,
            // Keyed by entity: it splits with the entities.
            lightning: _lightning,
            shown,
        } = self;
        Self {
            saved: lend(saved, &part.saves.weather),
            levels: levels.split(part),
            lightning: Lightning::default(),
            shown: shown.split(part),
        }
    }

    fn join(&mut self, other: Self) {
        let Self {
            saved,
            levels,
            lightning: _lightning,
            shown,
        } = other;
        give_back(&mut self.saved, saved);
        self.levels.join(levels);
        self.shown.join(shown);
    }
}
