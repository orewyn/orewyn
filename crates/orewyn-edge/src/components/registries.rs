//! The registry names and IDs that components refer to.

use std::collections::{BTreeMap, BTreeSet};

use crate::model::RegistrySync;

/// One registry: its names in the order of their IDs.
#[derive(Debug, Default)]
struct Registry {
    names: Vec<String>,
    ids: BTreeMap<String, i32>,
}

/// Every registry that a component can name, by its full name, the tags that clients are
/// told, and the properties of each block.
#[derive(Debug, Default)]
pub(crate) struct Registries {
    entries: BTreeMap<String, Registry>,
    tags: BTreeMap<String, BTreeSet<String>>,
    block_properties: BTreeMap<String, BTreeSet<String>>,
}

/// The name with `minecraft:` where it has no namespace.
pub(super) fn full(name: &str) -> String {
    if name.contains(':') {
        name.to_owned()
    } else {
        format!("minecraft:{name}")
    }
}

impl Registries {
    pub(crate) fn new(sync: &RegistrySync) -> Self {
        let registry = |names: &Vec<String>| Registry {
            names: names.clone(),
            ids: names.iter().cloned().zip(0..).collect(),
        };
        // A synchronized registry replaces a built-in one: the client has its order.
        let entries = sync.builtin.iter().chain(&sync.registries);
        let tags = sync.tags.iter().map(|(name, tags)| {
            let tags = tags.iter().map(|(tag, _)| tag.clone()).collect();
            (name.clone(), tags)
        });
        Self {
            entries: entries
                .map(|(name, entries)| (name.clone(), registry(entries)))
                .collect(),
            tags: tags.collect(),
            block_properties: sync.block_properties.clone(),
        }
    }

    fn get(&self, registry: &str) -> Option<&Registry> {
        self.entries.get(&format!("minecraft:{registry}"))
    }

    /// Whether clients know this tag of the registry.
    pub(crate) fn has_tag(&self, registry: &str, tag: &str) -> bool {
        let tags = self.tags.get(&format!("minecraft:{registry}"));
        tags.is_some_and(|tags| tags.contains(&full(tag)))
    }

    /// Whether the block has a property of this name.
    pub(crate) fn has_property(&self, block: &str, property: &str) -> bool {
        let properties = self.block_properties.get(&full(block));
        properties.is_some_and(|names| names.contains(property))
    }

    /// The ID of an entry; `minecraft:` may be left out of the entry.
    pub(crate) fn id(&self, registry: &str, entry: &str) -> Option<i32> {
        self.get(registry)?.ids.get(&full(entry)).copied()
    }

    /// The name of the entry with an ID.
    pub(crate) fn name(&self, registry: &str, id: i32) -> Option<&str> {
        let index = usize::try_from(id).ok()?;
        self.get(registry)?.names.get(index).map(String::as_str)
    }
}
