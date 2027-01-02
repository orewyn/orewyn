//! A player's counters.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::counters::{Counters, Key};
use super::{Stat, StatIds, StatType};

/// A player's counters, by type and key. They are read from a file by identifier, and found
/// by registry ID once [`Statistics::use_ids`] said which there are.
#[derive(Debug, Clone, Default)]
pub struct Statistics {
    /// Persistent, so that [`Statistics::frozen`] copies pointers.
    counters: Counters,
    /// What changed since the client last asked.
    changed: BTreeMap<StatType, BTreeSet<Key>>,
    /// The registries that the numbers of `counters` come from.
    ids: Option<Arc<StatIds>>,
}

impl Statistics {
    /// Keeps the counters of the keys that `ids` holds by their ID from now on.
    pub fn use_ids(&mut self, ids: &Arc<StatIds>) {
        if self.ids.as_ref().is_some_and(|held| Arc::ptr_eq(held, ids)) {
            return;
        }
        let named = self.named();
        let changed = self.changed_names();
        self.ids = Some(Arc::clone(ids));
        self.counters = Counters::of(ids);
        for (kind, name, value) in named {
            self.set(kind, &name, value);
        }
        self.changed.clear();
        for (kind, name) in changed {
            let key = self.key(kind, &name);
            self.changed.entry(kind).or_default().insert(key);
        }
    }

    /// The value of a counter; zero when it was never set.
    #[must_use]
    pub fn get(&self, kind: StatType, name: &str) -> i32 {
        self.value(kind, &self.key(kind, name))
    }

    /// [`Statistics::get`] by the registry ID of the key.
    #[must_use]
    pub fn get_number(&self, kind: StatType, number: i32) -> i32 {
        self.value(kind, &Key::Number(number))
    }

    /// The identifier of the key of `kind` that has the ID `number`; none before
    /// [`Statistics::use_ids`], or when the registry has no such ID.
    #[must_use]
    pub fn name_of(&self, kind: StatType, number: i32) -> Option<&Arc<str>> {
        self.ids.as_ref()?.name(kind, number)
    }

    /// Adds to a counter, stopping at the limits of the type, and gives its new value.
    pub fn add(&mut self, kind: StatType, name: &str, amount: i32) -> i32 {
        let key = self.key(kind, name);
        self.count(kind, key, amount)
    }

    /// [`Statistics::add`] by the registry ID of the key, which copies no text. It
    /// allocates only for a counter that is new or unchanged, and for the first change
    /// after a view took the counters, as `play_time` counts every tick. Counts nothing
    /// when [`Statistics::name_of`] knows no key of that ID, which could not be saved.
    pub fn add_number(&mut self, kind: StatType, number: i32, amount: i32) -> Option<i32> {
        self.name_of(kind, number)?;
        Some(self.count(kind, Key::Number(number), amount))
    }

    /// The counters as they stand, which later changes leave alone.
    #[cfg(feature = "instance")]
    #[must_use]
    pub fn frozen(&self) -> Self {
        Self {
            counters: self.counters.clone(),
            changed: BTreeMap::new(),
            ids: self.ids.clone(),
        }
    }

    /// Whether no counter changed since `held` was frozen from these.
    #[cfg(feature = "instance")]
    #[must_use]
    pub fn unchanged_since(&self, held: &Self) -> bool {
        self.counters.same(&held.counters)
    }

    /// Whether there is no counter.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.counters.is_empty()
    }

    /// Every counter in order of type and identifier.
    pub fn iter(&self) -> impl Iterator<Item = (StatType, Cow<'_, str>, i32)> {
        let mut named: Vec<_> = self
            .counters
            .iter()
            .filter_map(|(kind, key, value)| {
                let name = match key {
                    Key::Number(number) => Cow::Borrowed(&**self.name_of(kind, number)?),
                    Key::Name(name) => Cow::Owned(name.to_string()),
                };
                Some((kind, name, value))
            })
            .collect();
        named.sort_unstable_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
        named.into_iter()
    }

    /// The counters changed since the last call, for the client.
    pub fn take_changes(&mut self) -> Vec<Stat> {
        let changed = self.changed_names();
        self.changed.clear();
        changed
            .into_iter()
            .map(|(kind, name)| {
                let value = self.get(kind, &name);
                (kind, name, value)
            })
            .collect()
    }

    /// Makes the next [`Statistics::take_changes`] return every counter, as
    /// vanilla does for a player who joins.
    pub fn mark_all_changed(&mut self) {
        self.changed.clear();
        for (kind, key, _) in self.counters.iter() {
            self.changed.entry(kind).or_default().insert(key);
        }
    }

    /// Sets a counter, as a file has it.
    pub(super) fn set(&mut self, kind: StatType, name: &str, value: i32) {
        let key = self.key(kind, name);
        self.counters.set(kind, key, value);
    }

    fn key(&self, kind: StatType, name: &str) -> Key {
        let number = self.ids.as_ref().and_then(|ids| ids.number(kind, name));
        number.map_or_else(|| Key::Name(name.into()), Key::Number)
    }

    fn value(&self, kind: StatType, key: &Key) -> i32 {
        self.counters.get(kind, key).unwrap_or(0)
    }

    fn count(&mut self, kind: StatType, key: Key, amount: i32) -> i32 {
        let value = self.counters.add(kind, &key, amount);
        self.changed.entry(kind).or_default().insert(key);
        value
    }

    /// Every counter with an identifier of its own.
    fn named(&self) -> Vec<(StatType, String, i32)> {
        self.iter()
            .map(|(kind, name, value)| (kind, name.into_owned(), value))
            .collect()
    }

    /// What changed, in order of type and identifier.
    fn changed_names(&self) -> Vec<(StatType, String)> {
        let mut names: Vec<_> = self
            .changed
            .iter()
            .flat_map(|(&kind, keys)| keys.iter().map(move |key| (kind, key)))
            .filter_map(|(kind, key)| match key {
                Key::Number(number) => Some((kind, self.name_of(kind, *number)?.to_string())),
                Key::Name(name) => Some((kind, name.to_string())),
            })
            .collect();
        names.sort_unstable();
        names
    }
}

/// Equal when the counters are, whether they are kept by number or not.
impl PartialEq for Statistics {
    fn eq(&self, other: &Self) -> bool {
        self.iter().eq(other.iter())
    }
}

impl Eq for Statistics {}

type Named<S> = BTreeMap<StatType, BTreeMap<S, i32>>;

/// By identifier: numbers mean nothing to another game version.
impl Serialize for Statistics {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut types = Named::<Cow<'_, str>>::new();
        for (kind, name, value) in self.iter() {
            types.entry(kind).or_default().insert(name, value);
        }
        types.serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Statistics {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let mut statistics = Self::default();
        for (kind, counters) in Named::<String>::deserialize(deserializer)? {
            for (name, value) in counters {
                statistics.set(kind, &name, value);
            }
        }
        Ok(statistics)
    }
}
