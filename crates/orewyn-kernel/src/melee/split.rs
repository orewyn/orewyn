//! How the fights split by world.

use std::collections::BTreeMap;

use super::Melee;
use crate::kernel::split::{Part, Split, rows};

#[allow(
    clippy::unneeded_field_pattern,
    reason = "a new field must say how it splits"
)]
impl Split for Melee {
    fn split(&mut self, part: &Part) -> Self {
        let Self {
            fighters,
            asked,
            dying,
            fallen,
            waiting,
            numbered,
            // By the number of an action, which only the tick thread queues and reads.
            swings: _,
            effect_changes,
        } = self;
        Self {
            fighters: fighters.split(part),
            asked: rows(asked, |blow| part.has(blow.target)),
            dying: rows(dying, |death| part.has(death.id)),
            fallen: fallen
                .extract_if(.., |_, death| part.has(death.id))
                .collect(),
            waiting: waiting
                .extract_if(.., |_, blow| part.has(blow.target))
                .collect(),
            numbered: numbered.split(part),
            swings: BTreeMap::new(),
            effect_changes: effect_changes.split(part),
        }
    }

    fn join(&mut self, other: Self) {
        let Self {
            fighters,
            asked,
            dying,
            mut fallen,
            mut waiting,
            numbered,
            mut swings,
            effect_changes,
        } = other;
        self.fighters.join(fighters);
        self.asked.extend(asked);
        self.dying.extend(dying);
        self.fallen.append(&mut fallen);
        self.waiting.append(&mut waiting);
        self.numbered.join(numbered);
        self.swings.append(&mut swings);
        self.effect_changes.join(effect_changes);
    }
}
