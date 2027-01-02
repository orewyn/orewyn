//! How sleeping and respawn points split by world.

use super::Rest;
use crate::kernel::split::{Part, Split, rows};

impl Split for Rest {
    fn split(&mut self, part: &Part) -> Self {
        let Self {
            asleep,
            points,
            waiting,
            spread,
            asked,
        } = self;
        Self {
            asleep: asleep.split(part),
            points: points.split(part),
            waiting: waiting.split(part),
            spread: spread.split(part),
            asked: rows(asked, |ask| part.has(ask.player)),
        }
    }

    fn join(&mut self, other: Self) {
        let Self {
            asleep,
            points,
            waiting,
            spread,
            asked,
        } = other;
        self.asleep.join(asleep);
        self.points.join(points);
        self.waiting.join(waiting);
        self.spread.join(spread);
        self.asked.extend(asked);
    }
}
