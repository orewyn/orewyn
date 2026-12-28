//! How the acts on entities that wait split by world.

use std::collections::BTreeMap;

use super::EntityActs;
use crate::kernel::split::{Part, Split, rows};

#[allow(
    clippy::unneeded_field_pattern,
    reason = "a new field must say how it splits"
)]
impl Split for EntityActs {
    fn split(&mut self, part: &Part) -> Self {
        let Self {
            new,
            held,
            next,
            // Set only while the tick thread applies a decision.
            passing: _,
        } = self;
        // By the world of the act, as some have no player.
        let held: BTreeMap<_, _> = held
            .extract_if(.., |_, asking| part.has_world(&asking.world))
            .collect();
        Self {
            new: rows(new, |ticket| held.contains_key(ticket)),
            held,
            next: next.split(part),
            passing: None,
        }
    }

    fn join(&mut self, other: Self) {
        let Self {
            new,
            mut held,
            next,
            passing,
        } = other;
        self.new.extend(new);
        self.held.append(&mut held);
        self.next.join(next);
        self.passing = self.passing.take().or(passing);
    }
}
