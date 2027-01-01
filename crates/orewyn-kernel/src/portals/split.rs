//! How the portals split by world.

use std::collections::BTreeMap;

use super::Portals;
use crate::kernel::split::{Part, Split, rows};

impl Split for Portals {
    fn split(&mut self, part: &Part) -> Self {
        let Self {
            visits,
            travels,
            asked,
            unlinked,
            entries,
            // Keyed by entity, and only the step of the portals reads it, which runs on
            // the whole state.
            rested: _rested,
        } = self;
        Self {
            visits: visits.split(part),
            travels: travels.split(part),
            asked: rows(asked, |ask| part.has(ask.player)),
            unlinked: unlinked.split(part),
            entries: rows(entries, |((world, _), _)| part.has_world(world)),
            rested: BTreeMap::new(),
        }
    }

    fn join(&mut self, mut other: Self) {
        let Self {
            visits,
            travels,
            asked,
            unlinked,
            entries,
            rested,
        } = &mut other;
        self.visits.append(visits);
        self.travels.append(travels);
        self.asked.append(asked);
        self.unlinked.append(unlinked);
        self.entries.append(entries);
        self.rested.append(rested);
    }
}
