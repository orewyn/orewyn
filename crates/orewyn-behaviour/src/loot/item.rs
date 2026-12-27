//! The neutral item stack that loot produces: an item ID, a count and data
//! components as JSON ([ADR-0123](../../../docs/adr/ADR-0123-the-loot-crate-and-its-item-stack.md)).

use std::collections::BTreeMap;
use std::sync::Arc;

use serde_json::{Map, Value};

/// A namespaced ID such as `minecraft:stick`. Cloning it never allocates.
pub type Id = Arc<str>;

/// Data components by ID, in the JSON form of vanilla's codecs.
pub type Components = BTreeMap<Id, Arc<Value>>;

/// `name` as an ID, with `minecraft:` added when it has no namespace.
#[must_use]
pub fn id(name: &str) -> Id {
    if let Some(tag) = name.strip_prefix('#') {
        return Id::from(format!("#{}", id(tag)));
    }
    if name.contains(':') {
        Id::from(name)
    } else {
        Id::from(format!("minecraft:{name}"))
    }
}

/// One stack of items. Components hold only what differs from the item's defaults.
#[derive(Clone, Debug, PartialEq)]
pub struct ItemStack {
    /// The item.
    pub item: Id,
    /// How many. A stack with none is empty.
    pub count: i32,
    /// The changed components.
    pub components: Components,
}

impl ItemStack {
    /// `count` of `item` without components.
    #[must_use]
    pub fn new(item: Id, count: i32) -> Self {
        Self {
            item,
            count,
            components: Components::new(),
        }
    }

    /// Whether the stack holds nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.count <= 0
    }

    /// Whether the stack is not empty and holds `item`.
    #[must_use]
    pub fn is(&self, item: &str) -> bool {
        !self.is_empty() && &*self.item == item
    }

    /// Sets the count; a negative count is an empty stack.
    pub(crate) fn set_count(&mut self, count: i32) {
        self.count = count.max(0);
    }

    pub(crate) fn set(&mut self, component: &str, value: Value) {
        self.components.insert(Id::from(component), Arc::new(value));
    }

    /// The stack as vanilla's item codec writes it.
    #[must_use]
    pub fn to_json(&self) -> Value {
        let mut out = Map::new();
        out.insert("id".to_owned(), Value::from(&*self.item));
        out.insert("count".to_owned(), Value::from(self.count));
        if !self.components.is_empty() {
            let map = self.components.iter();
            let map = map.map(|(k, v)| (k.to_string(), Value::clone(v)));
            out.insert("components".to_owned(), Value::Object(map.collect()));
        }
        Value::Object(out)
    }
}
