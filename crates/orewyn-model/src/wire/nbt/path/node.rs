//! One step of a path, and vanilla's partial compare.

use crate::wire::nbt::{Nbt, NbtCompound, NbtList};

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

/// Whether `value` holds everything that `pattern` states.
pub(super) fn matches(pattern: &NbtCompound, value: &NbtCompound) -> bool {
    pattern
        .iter()
        .all(|(name, p)| value.get(name).is_some_and(|v| matches_tag(p, v)))
}

/// [`matches`] for a tag that may be no compound.
pub(super) fn matches_element(pattern: &NbtCompound, value: &Nbt) -> bool {
    value.as_compound().is_some_and(|c| matches(pattern, c))
}

fn matches_tag(pattern: &Nbt, value: &Nbt) -> bool {
    match (pattern, value) {
        (Nbt::Compound(p), Nbt::Compound(v)) => matches(p, v),
        (Nbt::List(p), Nbt::List(v)) if p.items().is_empty() => v.items().is_empty(),
        (Nbt::List(p), Nbt::List(v)) => p
            .items()
            .iter()
            .all(|p| v.items().iter().any(|v| matches_tag(p, v))),
        _ => pattern == value,
    }
}
