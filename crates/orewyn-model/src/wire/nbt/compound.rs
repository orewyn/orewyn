//! The entries of a compound: they keep their order.

use super::{Nbt, NbtCompound};

impl Nbt {
    fn sort(&mut self) {
        match self {
            Self::Compound(compound) => compound.sort(),
            Self::List(list) => list.items.iter_mut().for_each(Self::sort),
            _ => {}
        }
    }
}

impl NbtCompound {
    /// An empty compound.
    #[must_use]
    pub const fn new() -> Self {
        Self(Vec::new())
    }

    /// Sets `name` to `value`, replacing an earlier value with that name.
    pub fn insert(&mut self, name: impl Into<String>, value: Nbt) {
        let name = name.into();
        if let Some(slot) = self.0.iter_mut().find(|(n, _)| *n == name) {
            slot.1 = value;
        } else {
            self.0.push((name, value));
        }
    }

    /// Builder form of [`Self::insert`].
    #[must_use]
    pub fn with(mut self, name: impl Into<String>, value: Nbt) -> Self {
        self.insert(name, value);
        self
    }

    /// The value with this name.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&Nbt> {
        self.0.iter().find(|(n, _)| n == name).map(|(_, v)| v)
    }

    /// The value with this name, to change in place.
    pub fn get_mut(&mut self, name: &str) -> Option<&mut Nbt> {
        self.0.iter_mut().find(|(n, _)| n == name).map(|(_, v)| v)
    }

    /// Takes the value with this name out. The other entries keep their order.
    pub fn remove(&mut self, name: &str) -> Option<Nbt> {
        let at = self.0.iter().position(|(n, _)| n == name)?;
        Some(self.0.remove(at).1)
    }

    /// Puts the entries, and those of every compound inside, in the order of their names. Two
    /// compounds that differ only in order are then equal.
    pub fn sort(&mut self) {
        self.0.sort_by(|a, b| a.0.cmp(&b.0));
        for (_, value) in &mut self.0 {
            value.sort();
        }
    }

    /// The entries in order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &Nbt)> {
        self.0.iter().map(|(n, v)| (n.as_str(), v))
    }
}
