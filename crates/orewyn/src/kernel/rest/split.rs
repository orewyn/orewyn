//! How sleeping and respawn points split by world.

use super::Rest;
use crate::kernel::split::{Part, Split, rows};

impl Split for Rest {
    fn split(&mut self, part: &Part) -> Self {
        let Self {
            asleep,
            points,
            told,
            waiting,
            spread,
            phantoms,
            asked,
        } = self;
        Self {
            asleep: asleep.split(part),
            points: points.split(part),
            told: told.split(part),
            waiting: waiting.split(part),
            spread: spread.split(part),
            phantoms: phantoms.split(part),
            asked: rows(asked, |ask| part.has(ask.player)),
        }
    }

    fn join(&mut self, other: Self) {
        let Self {
            asleep,
            points,
            told,
            waiting,
            spread,
            phantoms,
            asked,
        } = other;
        self.asleep.join(asleep);
        self.points.join(points);
        self.told.join(told);
        self.waiting.join(waiting);
        self.spread.join(spread);
        self.phantoms.join(phantoms);
        self.asked.extend(asked);
    }
}
