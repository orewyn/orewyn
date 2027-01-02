//! Where the values are kept, laid out for the counters that change on every tick.

use std::sync::Arc;

use super::{StatIds, StatType};

/// What a counter of one type is found by.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Key {
    /// The registry ID of a key that the registries hold.
    Number(i32),
    /// The identifier of one that no registry holds, or of every key before
    /// [`super::Statistics::use_ids`].
    Name(Arc<str>),
}

/// Persistent, so that a clone copies two pointers.
#[derive(Debug, Clone, Default)]
pub(super) struct Counters {
    /// The custom statistics by their ID, which is small and dense. The counters of time
    /// are among them, so the first change after a view took them is one copy of this
    /// list, however many counters the player has.
    custom: Arc<[Option<i32>]>,
    /// Every other counter.
    rest: imbl::OrdMap<StatType, imbl::OrdMap<Key, i32>>,
}

impl Counters {
    /// No counter yet, with room for the custom statistics of `ids`.
    pub(super) fn of(ids: &StatIds) -> Self {
        Self {
            custom: vec![None; ids.count(StatType::Custom)].into(),
            rest: imbl::OrdMap::new(),
        }
    }

    pub(super) fn get(&self, kind: StatType, key: &Key) -> Option<i32> {
        match self.slot(kind, key) {
            Some(at) => self.custom[at],
            None => self.rest.get(&kind)?.get(key).copied(),
        }
    }

    pub(super) fn set(&mut self, kind: StatType, key: Key, value: i32) {
        match self.slot(kind, &key) {
            Some(at) => Arc::make_mut(&mut self.custom)[at] = Some(value),
            None => {
                self.rest.entry(kind).or_default().insert(key, value);
            }
        }
    }

    /// Adds to a counter, stopping at the limits of the type, and gives its new value.
    pub(super) fn add(&mut self, kind: StatType, key: &Key, amount: i32) -> i32 {
        if let Some(at) = self.slot(kind, key) {
            let held = &mut Arc::make_mut(&mut self.custom)[at];
            let value = held.map_or(amount, |v| v.saturating_add(amount));
            *held = Some(value);
            return value;
        }
        let of_kind = self.rest.entry(kind).or_default();
        if let Some(value) = of_kind.get_mut(key) {
            *value = value.saturating_add(amount);
            *value
        } else {
            of_kind.insert(key.clone(), amount);
            amount
        }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.custom.iter().all(Option::is_none) && self.rest.values().all(imbl::OrdMap::is_empty)
    }

    /// Every counter, in no order that callers may use.
    pub(super) fn iter(&self) -> impl Iterator<Item = (StatType, Key, i32)> {
        let custom = (0..).zip(self.custom.iter()).filter_map(|(number, value)| {
            value.map(|v| (StatType::Custom, Key::Number(number), v))
        });
        let rest = self.rest.iter().flat_map(|(&kind, counters)| {
            counters
                .iter()
                .map(move |(key, &value)| (kind, key.clone(), value))
        });
        custom.chain(rest)
    }

    /// Whether no counter changed since `held` was cloned from these.
    #[cfg(feature = "instance")]
    pub(super) fn same(&self, held: &Self) -> bool {
        Arc::ptr_eq(&self.custom, &held.custom) && self.rest.ptr_eq(&held.rest)
    }

    /// The place of a custom statistic in the list of them.
    fn slot(&self, kind: StatType, key: &Key) -> Option<usize> {
        match (kind, key) {
            (StatType::Custom, Key::Number(number)) => usize::try_from(*number)
                .ok()
                .filter(|&at| at < self.custom.len()),
            _ => None,
        }
    }
}
