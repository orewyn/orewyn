//! An item with its effective components, and comparing stored values.

use crate::wire::{Nbt, NbtCompound};

use super::PredicateData;

/// A stack as a predicate reads it.
#[derive(Debug, Clone, PartialEq)]
pub struct ItemView {
    /// The item's full ID.
    pub(super) id: String,
    /// How many.
    pub(super) count: i64,
    components: NbtCompound,
}

impl ItemView {
    /// A stack of `count` of `id`, with the changes that a stack stores: `name` sets a
    /// component and `!name` takes a default away.
    #[must_use]
    pub fn new(id: &str, count: i64, changes: &NbtCompound, data: &dyn PredicateData) -> Self {
        let mut components = data.defaults(id).unwrap_or_default();
        for (name, value) in changes.iter() {
            if let Some(removed) = name.strip_prefix('!') {
                components.remove(removed);
            } else {
                let stored = data.component(name, value);
                components.insert(name, stored.unwrap_or_else(|_| value.clone()));
            }
        }
        Self {
            id: id.to_owned(),
            count,
            components,
        }
    }

    /// A stack as vanilla stores it, `{id, count, components}`, as a container holds it.
    #[must_use]
    pub fn stored(stack: &Nbt, data: &dyn PredicateData) -> Option<Self> {
        let stack = stack.as_compound()?;
        let id = stack.get("id")?.as_str()?;
        let count = stack.get("count").and_then(super::collection::whole);
        let empty = NbtCompound::new();
        let changes = stack.get("components").and_then(Nbt::as_compound);
        Some(Self::new(
            id,
            count.unwrap_or(1),
            changes.unwrap_or(&empty),
            data,
        ))
    }

    /// The component of a full name, in its stored form.
    pub(super) fn component(&self, name: &str) -> Option<&Nbt> {
        self.components.get(name)
    }
}

/// Whether two stored values are the same. The order of a compound does not count.
pub(super) fn same(a: &Nbt, b: &Nbt) -> bool {
    match (a, b) {
        (Nbt::Compound(a), Nbt::Compound(b)) => {
            a.len() == b.len() && a.iter().all(|(k, a)| b.get(k).is_some_and(|b| same(a, b)))
        }
        (Nbt::List(a), Nbt::List(b)) => {
            a.items().len() == b.items().len()
                && a.items().iter().zip(b.items()).all(|(a, b)| same(a, b))
        }
        (a, b) => a == b,
    }
}
