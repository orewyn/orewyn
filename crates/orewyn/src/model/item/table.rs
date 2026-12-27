//! The items of the data, by name and by registry ID.

use std::collections::BTreeMap;
use std::sync::Arc;

use super::ItemKind;

/// Every item of the data.
#[derive(Debug, Clone, Default)]
pub struct ItemTable {
    by_name: BTreeMap<String, Arc<ItemKind>>,
    by_id: BTreeMap<i32, Arc<ItemKind>>,
}

impl ItemTable {
    /// A table of these items.
    #[must_use]
    pub fn new(items: impl IntoIterator<Item = ItemKind>) -> Self {
        let mut table = Self::default();
        for item in items {
            let item = Arc::new(item);
            table.by_id.insert(item.id, Arc::clone(&item));
            table.by_name.insert(item.name.clone(), item);
        }
        table
    }

    /// The item of a name; `minecraft:` may be left out.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&Arc<ItemKind>> {
        if name.contains(':') {
            self.by_name.get(name)
        } else {
            self.by_name.get(&format!("minecraft:{name}"))
        }
    }

    /// The registry IDs of all the items.
    #[cfg(feature = "instance")]
    pub(crate) fn ids(&self) -> impl Iterator<Item = i32> + '_ {
        self.by_id.keys().copied()
    }

    /// The item with a registry ID.
    #[must_use]
    pub fn by_id(&self, id: i32) -> Option<&Arc<ItemKind>> {
        self.by_id.get(&id)
    }

    /// How many items there are.
    #[must_use]
    pub(super) fn len(&self) -> usize {
        self.by_id.len()
    }

    /// Whether the table has no item.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.by_id.is_empty()
    }
}
