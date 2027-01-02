//! What is kept by the ID of a save, which several worlds can have: clocks, rules, borders
//! and weather timers. The steps that run for a world only read them, so a part gets a copy
//! of the rows of its saves and the whole keeps its own.

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};

use super::Part;

/// The IDs under which the worlds of a part keep what saves keep.
#[derive(Debug, Default)]
pub(crate) struct Saves {
    pub(crate) clocks: BTreeSet<String>,
    pub(crate) rules: BTreeSet<String>,
    pub(crate) borders: BTreeSet<String>,
    pub(crate) weather: BTreeSet<String>,
}

impl Saves {
    /// The saves of the worlds of `part`. A world with no slot keeps its own, under its ID.
    pub(crate) fn of<S>(
        part: &Part,
        slots: &BTreeMap<String, S>,
        id: impl Fn(&S) -> &str,
    ) -> BTreeSet<String> {
        let of = |world: &String| slots.get(world).map_or(world.as_str(), &id).to_owned();
        part.worlds.iter().map(of).collect()
    }
}

/// A copy of the rows of `ids`.
pub(crate) fn lend<V: Clone>(
    rows: &BTreeMap<String, V>,
    ids: &BTreeSet<String>,
) -> BTreeMap<String, V> {
    ids.iter()
        .filter_map(|id| Some((id.clone(), rows.get(id)?.clone())))
        .collect()
}

/// Takes back what a part was lent: only a row that the part read first is new. A debug
/// build reports a part that changed a row, which would be lost.
pub(crate) fn give_back<V: PartialEq>(rows: &mut BTreeMap<String, V>, lent: BTreeMap<String, V>) {
    for (id, value) in lent {
        match rows.entry(id) {
            Entry::Vacant(new) => {
                new.insert(value);
            }
            Entry::Occupied(kept) => {
                debug_assert!(*kept.get() == value, "a part changed what worlds share");
            }
        }
    }
}
