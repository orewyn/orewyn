//! The registry names and IDs that components refer to.

use std::collections::BTreeMap;

/// One registry: its names in the order of their IDs.
#[derive(Debug, Default)]
struct Registry {
    names: Vec<String>,
    ids: BTreeMap<String, i32>,
}

/// Every registry that a component can name, by its full name.
#[derive(Debug, Default)]
pub(crate) struct Registries(BTreeMap<String, Registry>);

impl Registries {
    pub(crate) fn new<'a>(lists: impl IntoIterator<Item = &'a (String, Vec<String>)>) -> Self {
        let registry = |names: &Vec<String>| Registry {
            names: names.clone(),
            ids: names.iter().cloned().zip(0..).collect(),
        };
        Self(
            lists
                .into_iter()
                .map(|(name, entries)| (name.clone(), registry(entries)))
                .collect(),
        )
    }

    fn get(&self, registry: &str) -> Option<&Registry> {
        self.0.get(&format!("minecraft:{registry}"))
    }

    /// The ID of an entry; `minecraft:` may be left out of the entry.
    pub(crate) fn id(&self, registry: &str, entry: &str) -> Option<i32> {
        let ids = &self.get(registry)?.ids;
        if entry.contains(':') {
            ids.get(entry).copied()
        } else {
            ids.get(&format!("minecraft:{entry}")).copied()
        }
    }

    /// The name of the entry with an ID.
    pub(crate) fn name(&self, registry: &str, id: i32) -> Option<&str> {
        let index = usize::try_from(id).ok()?;
        self.get(registry)?.names.get(index).map(String::as_str)
    }
}
