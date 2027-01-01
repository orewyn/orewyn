//! The tags of players and entities, which `tag` writes and `tag=` reads. They are saved as
//! vanilla's `Tags`.

mod split;
use std::collections::{BTreeMap, BTreeSet};

use crate::kernel::store::EntityId;
use orewyn_model::wire::{Nbt, NbtCompound, NbtList, encode_to_vec};

/// The most tags of one entity, as vanilla's.
const MOST: usize = 1024;

/// The longest tag, in bytes.
pub const LONGEST: usize = 1024;

/// Whether the tag is one word, as Brigadier reads it, which `tag=` can name.
#[must_use]
pub fn is_word(tag: &str) -> bool {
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

    /// Gives one the `Tags` of the entity NBT `nbt`, and returns the NBT without them, so
    /// that a tag that is removed later is not saved from it again.
    pub(crate) fn take_from(&mut self, id: EntityId, nbt: Vec<u8>) -> Vec<u8> {
        let Ok(mut entity) = NbtCompound::decode_stored(&mut &*nbt) else {
            return nbt;
        };
        let Some(Nbt::List(tags)) = entity.remove("Tags") else {
            return nbt;
        };
        for tag in tags.items().iter().filter_map(Nbt::as_str) {
            self.add(id, tag);
        }
        encode_to_vec(&entity)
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

/// The `Tags` of the entity NBT `nbt`.
pub(crate) fn tags_in(nbt: &[u8]) -> BTreeSet<String> {
    // Most entities have no tags, and the name of the list is found without reading them all.
    if !nbt.windows(4).any(|bytes| bytes == b"Tags") {
        return BTreeSet::new();
    }
    let Ok(entity) = NbtCompound::decode_stored(&mut &*nbt) else {
        return BTreeSet::new();
    };
    let Some(Nbt::List(tags)) = entity.get("Tags") else {
        return BTreeSet::new();
    };
    let words = tags.items().iter().filter_map(Nbt::as_str);
    words.map(str::to_owned).collect()
}

/// The `Tags` of the entity NBT `nbt` with the tag, or without it, as a list. `None` if
/// that changes nothing, or the data does not read and is left as it is.
pub(crate) fn retagged(nbt: &[u8], tag: &str, add: bool) -> Option<Nbt> {
    if !nbt.is_empty() && NbtCompound::decode_stored(&mut &*nbt).is_err() {
        return None;
    }
    let mut tags = tags_in(nbt);
    let changed = if add {
        tags.len() < MOST && tags.insert(tag.to_owned())
    } else {
        tags.remove(tag)
    };
    let words = tags.into_iter().map(Nbt::String).collect();
    NbtList::new(words).ok().filter(|_| changed).map(Nbt::List)
}

/// Gives the fields `nbt` of a minecart or boat the tag, or takes it away. Returns whether
/// that changed them.
pub(crate) fn retag(nbt: &mut Vec<u8>, tag: &str, add: bool) -> bool {
    let Some(tags) = retagged(nbt, tag, add) else {
        return false;
    };
    let mut entity = NbtCompound::decode_stored(&mut &**nbt).unwrap_or_default();
    if matches!(&tags, Nbt::List(list) if list.items().is_empty()) {
        entity.remove("Tags");
    } else {
        entity.insert("Tags", tags);
    }
    *nbt = encode_to_vec(&entity);
    true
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
