//! Taking values out of lists and compounds, and changing them, without a copy.

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

use super::{Nbt, NbtCompound, NbtList};

impl NbtList {
    /// The items, by value.
    #[must_use]
    pub fn into_items(self) -> Vec<Nbt> {
        self.items
    }

    /// The compounds among the items, to change in place. Their type stays.
    pub fn compounds_mut(&mut self) -> impl Iterator<Item = &mut NbtCompound> {
        self.items.iter_mut().filter_map(|item| match item {
            Nbt::Compound(c) => Some(c),
            _ => None,
        })
    }
}

impl NbtCompound {
    /// The values in order, to change in place.
    pub fn values_mut(&mut self) -> impl Iterator<Item = &mut Nbt> {
        self.0.iter_mut().map(|(_, value)| value)
    }

    /// The entries in order, by value.
    pub fn into_entries(self) -> impl Iterator<Item = (String, Nbt)> {
        self.0.into_iter()
    }
}

/// [`NbtCompound::insert`] for many entries. It looks each name up in an index, not along
/// the entries, so that a compound of a million names from a file does not take hours.
impl Extend<(String, Nbt)> for NbtCompound {
    fn extend<T: IntoIterator<Item = (String, Nbt)>>(&mut self, entries: T) {
        let names = self.0.iter().enumerate();
        let mut at: BTreeMap<String, usize> = names.map(|(i, (n, _))| (n.clone(), i)).collect();
        for (name, value) in entries {
            if let Some(slot) = at.get(&name).and_then(|i| self.0.get_mut(*i)) {
                slot.1 = value;
            } else {
                at.insert(name.clone(), self.0.len());
                self.0.push((name, value));
            }
        }
    }
}
