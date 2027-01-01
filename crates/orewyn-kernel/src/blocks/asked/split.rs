//! How what waits on blocks splits by world.

use std::collections::BTreeMap;

use super::Asked;
use crate::kernel::split::{Part, Split, rows};

impl Split for Asked {
    fn split(&mut self, part: &Part) -> Self {
        let Self { new, held, next } = self;
        let held: BTreeMap<_, _> = held
            .extract_if(.., |_, waiting| part.has(waiting.player))
            .collect();
        Self {
            new: rows(new, |ticket| held.contains_key(ticket)),
            held,
            next: next.split(part),
        }
    }

    fn join(&mut self, other: Self) {
        let Self {
            new,
            mut held,
            next,
        } = other;
        self.new.extend(new);
        self.held.append(&mut held);
        self.next.join(next);
    }
}
