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
    /// The entries in order, by value.
    pub fn into_entries(self) -> impl Iterator<Item = (String, Nbt)> {
        self.0.into_iter()
    }
}
