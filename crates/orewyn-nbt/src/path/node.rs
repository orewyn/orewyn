//! One step of a path, and vanilla's partial compare.

use alloc::string::String;

use crate::{Nbt, NbtCompound, NbtList};

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Node {
    /// `{...}` at the start: the root, if it matches.
    Root(NbtCompound),
    /// `name` or `name{...}`: an entry of a compound.
    Key {
        name: String,
        filter: Option<NbtCompound>,
    },
    /// `[]`: every element.
    All,
    /// `[n]`: one element, from the end if negative.
    Index(i32),
    /// `[{...}]`: every compound element that matches.
    Match(NbtCompound),
}

impl Node {
    /// The empty tag that vanilla creates for this step to work on.
    pub(super) fn container(&self) -> Nbt {
        match self {
            Self::Root(_) | Self::Key { .. } => Nbt::Compound(NbtCompound::new()),
            Self::All | Self::Index(_) | Self::Match(_) => Nbt::List(NbtList::default()),
        }
    }
}

/// Whether `value` is a compound that holds everything that `pattern` states.
pub(super) fn matches_element(pattern: &NbtCompound, value: &Nbt) -> bool {
    value.as_compound().is_some_and(|c| c.holds(pattern))
}
