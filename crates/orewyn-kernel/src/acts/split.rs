//! How the acts that wait split by world.

use std::collections::BTreeMap;

use super::Acts;
use crate::kernel::split::{Part, Split, rows};

impl Split for Acts {
    fn split(&mut self, part: &Part) -> Self {
        let Self {
            new,
            held,
            next,
            standing,
            seen,
            given,
        } = self;
        let held: BTreeMap<_, _> = held
            .extract_if(.., |_, waiting| part.has(waiting.player))
            .collect();
        Self {
            new: rows(new, |ticket| held.contains_key(ticket)),
            held,
            next: next.split(part),
            standing: standing.split(part),
            seen: seen.split(part),
            given: given.split(part),
        }
    }

    fn join(&mut self, other: Self) {
        let Self {
            new,
            mut held,
            next,
            standing,
            seen,
            given,
        } = other;
        self.new.extend(new);
        self.held.append(&mut held);
        self.next.join(next);
        self.standing.join(standing);
        self.seen.join(seen);
        self.given.join(given);
    }
}
