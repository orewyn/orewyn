//! The item names that plugins use, from the vanilla data.

use std::collections::BTreeMap;
use std::sync::Arc;

use super::Worlds;

impl Worlds {
    /// Replaces the item registry: each item name with its ID.
    pub fn set_item_registry(&self, items: Arc<BTreeMap<String, i32>>) {
        if let Ok(mut i) = self.items.write() {
            *i = items;
        }
    }

    /// The ID of an item by name; `minecraft:` may be left out.
    ///
    /// # Errors
    ///
    /// There is no item with that name.
    pub fn item_id(&self, name: &str) -> Result<i32, String> {
        let full = if name.contains(':') {
            name.to_owned()
        } else {
            format!("minecraft:{name}")
        };
        self.items
            .read()
            .map_err(|_| super::lock_err())?
            .get(&full)
            .copied()
            .ok_or_else(|| format!("no item `{name}`"))
    }
}
