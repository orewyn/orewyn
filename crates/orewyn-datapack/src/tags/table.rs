//! The resolved tags, as every reader holds them: one copy, shared by a pointer
//! ([ADR-2689](../../../../docs/adr/ADR-2689-readers-share-the-resolved-tags.md)).

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

const VANILLA: &str = "minecraft:";

/// One tag of a registry.
#[derive(Debug)]
pub struct Tag {
    name: Box<str>,
    members: Box<[Arc<str>]>,
    /// The places of `members`, ordered by name, which a lookup searches.
    sorted: Box<[u32]>,
}

impl Tag {
    fn new(name: String, members: Vec<String>, names: &mut BTreeSet<Arc<str>>) -> Self {
        let members: Box<[Arc<str>]> = members.into_iter().map(|m| intern(m, names)).collect();
        let mut sorted: Vec<u32> = (0..).zip(&members).map(|(place, _)| place).collect();
        sorted.sort_unstable_by_key(|&place| members.get(place as usize));
        Self {
            name: name.into(),
            members,
            sorted: sorted.into(),
        }
    }

    /// The full ID, such as `minecraft:logs`.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The members in the order the game's `HolderSet` holds them: the files' order, pack
    /// after pack, a nested tag in place, each once. A draw picks by position.
    #[must_use]
    pub fn members(&self) -> &[Arc<str>] {
        &self.members
    }

    /// The members ordered by name.
    pub fn sorted(&self) -> impl Iterator<Item = &Arc<str>> {
        let places = self.sorted.iter();
        places.filter_map(|&place| self.members.get(place as usize))
    }

    /// Whether `member`, a full ID such as `minecraft:dirt`, is in the tag.
    #[must_use]
    pub fn contains(&self, member: &str) -> bool {
        let named = |&place: &u32| self.members.get(place as usize).map(AsRef::as_ref);
        self.sorted
            .binary_search_by(|place| named(place).cmp(&Some(member)))
            .is_ok()
    }
}

/// How `name` orders against `path` with the namespace `minecraft`.
fn after_vanilla(name: &str, path: &str) -> Ordering {
    match name.split_at_checked(VANILLA.len()) {
        Some((namespace, rest)) => namespace.cmp(VANILLA).then_with(|| rest.cmp(path)),
        None => name.cmp(VANILLA),
    }
}

/// The one copy of `name`.
fn intern(name: String, names: &mut BTreeSet<Arc<str>>) -> Arc<str> {
    if let Some(held) = names.get(name.as_str()) {
        return Arc::clone(held);
    }
    let held: Arc<str> = name.into();
    names.insert(Arc::clone(&held));
    held
}

/// The tags of one registry. A clone shares them.
#[derive(Debug, Clone, Default)]
pub struct RegistryTags(Arc<[Tag]>);

impl RegistryTags {
    /// The tag `tag`, with or without `minecraft:`. A lookup does not allocate.
    #[must_use]
    pub fn get(&self, tag: &str) -> Option<&Tag> {
        let found = if tag.contains(':') {
            self.0.binary_search_by(|t| (*t.name).cmp(tag))
        } else {
            self.0.binary_search_by(|t| after_vanilla(&t.name, tag))
        };
        self.0.get(found.ok()?)
    }

    /// Whether `member`, a full ID, is in the tag `tag`.
    #[must_use]
    pub fn contains(&self, tag: &str, member: &str) -> bool {
        self.get(tag).is_some_and(|t| t.contains(member))
    }

    /// The members of `tag` in the order of the files, none if there is no such tag.
    #[must_use]
    pub fn members(&self, tag: &str) -> &[Arc<str>] {
        self.get(tag).map_or(&[], Tag::members)
    }

    /// Every tag, ordered by name.
    pub fn iter(&self) -> impl Iterator<Item = &Tag> {
        self.0.iter()
    }
}

/// The tags of every registry. A registry is named by its folder, such as `block` or
/// `worldgen/biome`, and a tag and its members by their full IDs. A clone shares them.
#[derive(Debug, Clone, Default)]
pub struct Tags {
    registries: BTreeMap<String, RegistryTags>,
    digest: u64,
}

impl Tags {
    /// `resolved` holds the members of each tag of each registry, in the order of the files.
    pub(super) fn new(
        resolved: BTreeMap<String, BTreeMap<String, Vec<String>>>,
        digest: u64,
    ) -> Self {
        let mut names = BTreeSet::new();
        let registries = resolved
            .into_iter()
            .map(|(registry, tags)| {
                let tags = tags.into_iter();
                let tags = tags.map(|(tag, members)| Tag::new(tag, members, &mut names));
                (registry, RegistryTags(tags.collect()))
            })
            .collect();
        Self { registries, digest }
    }

    /// The tags of one registry, to keep.
    #[must_use]
    pub fn registry(&self, registry: &str) -> RegistryTags {
        self.registries.get(registry).cloned().unwrap_or_default()
    }

    /// The members of `tag`, with or without `#` and `minecraft:`, in the order of the
    /// files and each once.
    #[must_use]
    pub fn members(&self, registry: &str, tag: &str) -> Option<&[Arc<str>]> {
        let tag = tag.strip_prefix('#').unwrap_or(tag);
        self.registries.get(registry)?.get(tag).map(Tag::members)
    }

    /// Every tag of a registry with its members.
    pub fn of(&self, registry: &str) -> impl Iterator<Item = (&str, &[Arc<str>])> {
        let tags = self.registries.get(registry).into_iter();
        let tags = tags.flat_map(RegistryTags::iter);
        tags.map(|t| (t.name(), t.members()))
    }

    /// The registries that have tags.
    pub fn registries(&self) -> impl Iterator<Item = &str> {
        self.registries.keys().map(String::as_str)
    }

    /// A number that differs when packs gave other files; 0 if they gave none.
    #[must_use]
    pub fn from_packs(&self) -> u64 {
        self.digest
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tag_and_a_member_are_found_in_the_order_of_the_files() {
        let members: Vec<String> = ["c:z", "minecraft:b", "minecraft:a"]
            .map(str::to_owned)
            .into();
        let names = ["c:stones", "minecraft:logs", "z:logs"];
        let tags = names.map(|name| (name.to_owned(), members.clone()));
        let all = Tags::new([("block".to_owned(), tags.into())].into(), 0);
        let block = all.registry("block");
        for name in ["c:stones", "minecraft:logs", "logs", "z:logs"] {
            let tag = block.get(name).map(Tag::members);
            let found: Option<Vec<&str>> = tag.map(|m| m.iter().map(AsRef::as_ref).collect());
            assert_eq!(
                found,
                Some(vec!["c:z", "minecraft:b", "minecraft:a"]),
                "{name}"
            );
        }
        assert!(block.get("stones").is_none() && block.get("minecraft:log").is_none());
        for member in &members {
            assert!(block.contains("logs", member), "{member}");
        }
        assert!(!block.contains("logs", "minecraft:c"));
        let sorted = block.get("logs").into_iter().flat_map(Tag::sorted);
        assert!(
            sorted
                .map(AsRef::as_ref)
                .eq(["c:z", "minecraft:a", "minecraft:b"])
        );
    }
}
