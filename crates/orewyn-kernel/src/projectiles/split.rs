//! How the projectiles split by world.

use super::Projectiles;
use crate::kernel::split::{Part, Split};

impl Split for Projectiles {
    fn split(&mut self, part: &Part) -> Self {
        let Self {
            made,
            moves,
            draws,
            clouds,
            spins,
            bobbers,
        } = self;
        Self {
            made: made.split(part),
            moves: moves.split(part),
            draws: draws.split(part),
            clouds: clouds.split(part),
            spins: spins.split(part),
            bobbers: bobbers.split(part),
        }
    }

    fn join(&mut self, other: Self) {
        let Self {
            made,
            moves,
            draws,
            clouds,
            spins,
            bobbers,
        } = other;
        self.made.join(made);
        self.moves.join(moves);
        self.draws.join(draws);
        self.clouds.join(clouds);
        self.spins.join(spins);
        self.bobbers.join(bobbers);
    }
}
