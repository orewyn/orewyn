//! Block, fluid and item tags, with the packs of the world on top of vanilla's.

use std::collections::{BTreeMap, BTreeSet};

/// The tags of one registry.
pub struct Tags {
    sets: BTreeMap<String, BTreeSet<String>>,
    /// The members in the order of the files, for draws that depend on it.
    raw: BTreeMap<String, Vec<String>>,
}

/// A tag as this type names it: without `minecraft:`.
fn short(tag: &str) -> &str {
    tag.strip_prefix("minecraft:").unwrap_or(tag)
}

impl Tags {
    /// The tags of a registry (`block`, `fluid`) of `all`.
    #[must_use]
    pub fn of(all: &orewyn_datapack::Tags, kind: &str) -> Self {
        let raw: BTreeMap<String, Vec<String>> = all
            .of(kind)
            .map(|(tag, members)| (short(tag).to_owned(), members.to_vec()))
            .collect();
        let sets = raw
            .iter()
            .map(|(tag, members)| (tag.clone(), members.iter().cloned().collect()))
            .collect();
        Self { sets, raw }
    }

    /// Every tag with its members, by name without a namespace.
    pub fn all(&self) -> impl Iterator<Item = (&str, &BTreeSet<String>)> {
        self.sets.iter().map(|(name, set)| (name.as_str(), set))
    }

    /// The members in the order the game's `HolderSet` holds them: the file's order, a
    /// nested tag in place, each block once.
    #[must_use]
    pub fn ordered(&self, tag: &str) -> Vec<&str> {
        let members = self.raw.get(short(tag)).into_iter().flatten();
        members.map(String::as_str).collect()
    }

    /// Whether `member` (such as `minecraft:dirt`) is in the tag `tag` (such as
    /// `minecraft:dirt` or `dirt`).
    #[must_use]
    pub fn contains(&self, tag: &str, member: &str) -> bool {
        self.sets
            .get(short(tag))
            .is_some_and(|s| s.contains(member))
    }

    /// The members of a tag.
    #[must_use]
    pub fn members(&self, tag: &str) -> Vec<&str> {
        let mut v: Vec<&str> = self
            .sets
            .get(short(tag))
            .into_iter()
            .flatten()
            .map(String::as_str)
            .collect();
        v.sort_unstable();
        v
    }
}
