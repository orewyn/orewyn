//! How the notes of the item flow split by world.

use std::collections::BTreeMap;

use super::ItemFlow;
use super::census::Census;
use crate::kernel::split::{Part, Split};

/// The flow is counted once a tick on the whole state. A part starts with no note and
/// hands what its steps noted back, in the order of the worlds.
impl Split for ItemFlow {
    fn split(&mut self, _: &Part) -> Self {
        let Self {
            on,
            notes: _notes,
            made: _made,
            // Set and unset within one call.
            spawning: _spawning,
            // Of the count at the end of the tick.
            last: _last,
            out: _out,
        } = self;
        Self {
            on: *on,
            notes: BTreeMap::new(),
            made: BTreeMap::new(),
            spawning: None,
            last: Census::default(),
            out: Vec::new(),
        }
    }

    fn join(&mut self, other: Self) {
        let Self {
            on: _on,
            notes,
            made,
            spawning: _spawning,
            last: _last,
            mut out,
        } = other;
        // The later note wins, as when one world runs after the other.
        self.notes.extend(notes);
        for (item, (cause, count)) in made {
            let kept = self.made.entry(item).or_insert((cause, 0));
            *kept = (cause, kept.1 + count);
        }
        self.out.append(&mut out);
    }
}
