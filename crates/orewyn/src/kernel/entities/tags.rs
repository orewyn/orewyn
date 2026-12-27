//! The tags of players and entities, which `tag` writes and `tag=` reads. They are saved as
//! vanilla's `Tags`.

use std::collections::{BTreeMap, BTreeSet};

use crate::kernel::store::EntityId;

/// The most tags of one entity, as vanilla's.
const MOST: usize = 1024;

/// The longest tag, in bytes.
pub(crate) const LONGEST: usize = 1024;

/// Whether the tag is one word, as Brigadier reads it, which `tag=` can name.
pub(crate) fn is_word(tag: &str) -> bool {
    tag.bytes()
        .all(|b| b.is_ascii_alphanumeric() || b"_-.+".contains(&b))
}

/// The tags of every player and entity that has one.
#[derive(Debug, Default)]
pub(crate) struct Tags {
    held: BTreeMap<EntityId, BTreeSet<String>>,
    /// Those whose tags changed since plugins were last shown them.
    changed: BTreeSet<EntityId>,
}

impl Tags {
    /// The tags of one, sorted.
    pub(crate) fn of(&self, id: EntityId) -> impl Iterator<Item = &String> {
        self.held.get(&id).into_iter().flatten()
    }

    pub(crate) fn has(&self, id: EntityId, tag: &str) -> bool {
        self.held.get(&id).is_some_and(|t| t.contains(tag))
    }

    /// The tags of one as they are saved.
    pub(crate) fn saved(&self, id: EntityId) -> Vec<String> {
        self.of(id).cloned().collect()
    }

    /// Whether the tag is new on it and it had room.
    pub(crate) fn add(&mut self, id: EntityId, tag: &str) -> bool {
        let tags = self.held.entry(id).or_default();
        let new = tags.len() < MOST && tags.insert(tag.to_owned());
        if new {
            self.changed.insert(id);
        }
        new
    }

    /// Whether it had the tag.
    pub(crate) fn remove(&mut self, id: EntityId, tag: &str) -> bool {
        let Some(tags) = self.held.get_mut(&id) else {
            return false;
        };
        let had = tags.remove(tag);
        if tags.is_empty() {
            self.held.remove(&id);
        }
        if had {
            self.changed.insert(id);
        }
        had
    }

    /// Gives one the tags that were saved.
    pub(crate) fn load(&mut self, id: EntityId, saved: &[String]) {
        for tag in saved {
            self.add(id, tag);
        }
    }

    /// Gives it these tags and no others.
    pub(crate) fn replace(&mut self, id: EntityId, tags: &[String]) {
        self.forget(id);
        self.load(id, tags);
    }

    pub(crate) fn forget(&mut self, id: EntityId) {
        if self.held.remove(&id).is_some() {
            self.changed.insert(id);
        }
    }

    /// Those that changed since the last call; some may be gone.
    pub(crate) fn take_changed(&mut self) -> BTreeSet<EntityId> {
        std::mem::take(&mut self.changed)
    }

    /// Every entity that has a tag.
    pub(crate) fn tagged(&self) -> impl Iterator<Item = EntityId> {
        self.held.keys().copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_entity_takes_1024_tags_at_most() {
        let mut tags = Tags::default();
        let id = EntityId(1);
        for n in 0..MOST {
            assert!(tags.add(id, &n.to_string()), "{n}");
        }
        assert!(!tags.add(id, "more"));
        assert!(tags.remove(id, "0") && tags.add(id, "more"));
    }
}
