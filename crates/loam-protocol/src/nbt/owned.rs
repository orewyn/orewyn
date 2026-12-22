//! Taking values out of lists and compounds without a copy.

use super::{Nbt, NbtCompound, NbtList};

impl NbtList {
    /// The items, by value.
    #[must_use]
    pub fn into_items(self) -> Vec<Nbt> {
        self.items
    }
}

impl NbtCompound {
    /// Takes the value with this name out.
    pub fn remove(&mut self, name: &str) -> Option<Nbt> {
        let at = self.0.iter().position(|(n, _)| n == name)?;
        Some(self.0.remove(at).1)
    }

    /// The entries in order, by value.
    pub fn into_entries(self) -> impl Iterator<Item = (String, Nbt)> {
        self.0.into_iter()
    }
}
