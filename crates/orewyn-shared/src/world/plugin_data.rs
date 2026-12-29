//! The rules of the values that plugins store: whose key it is, who can change it and how much an
//! owner holds ([ADR-0424](../../../../docs/adr/ADR-0424-data-that-plugins-store.md)).

use crate::nbt;
use crate::world::prelude::{Box, String, ToOwned, Vec};
use crate::world::tag::{Compound, Tag};
use alloc::format;

/// The most bytes that one world, chunk or block holds.
pub const MAX_OWNER: usize = 32 << 10;
/// The most bytes that a chunk holds, its blocks included.
pub const MAX_CHUNK: usize = 1 << 20;
/// The most lists and groups inside one another in a value. Storage wraps a value in a few
/// more, and a chunk that is nested too deep cannot be read back.
pub const MAX_DEPTH: usize = 64;
/// The most bytes of a key.
const MAX_KEY: usize = 256;

fn decode(bytes: &[u8]) -> Result<Compound, String> {
    if bytes.is_empty() {
        return Ok(Compound::new());
    }
    nbt::read_unnamed(bytes).map_err(|e| format!("{e}"))
}

/// An entry as it is stored: the value in `v`, and `s` when others can change it.
fn entry(value: Tag, shared: bool) -> Tag {
    let mut out = Compound::from([("v".into(), value)]);
    if shared {
        out.insert("s".into(), Tag::Byte(1));
    }
    Tag::Compound(out)
}

fn is_shared(entry: &Tag) -> bool {
    matches!(entry, Tag::Compound(e) if e.get("s") == Some(&Tag::Byte(1)))
}

fn fits(value: &Tag, left: usize) -> bool {
    let mut inside: Box<dyn Iterator<Item = &Tag>> = match value {
        Tag::List(items) => Box::new(items.iter()),
        Tag::Compound(fields) => Box::new(fields.values()),
        _ => return true,
    };
    left > 0 && inside.all(|v| fits(v, left - 1))
}

/// What `plugin` stores when it asks to set `key` of an owner that holds `current` to
/// `asked`: `None` removes the key.
///
/// # Errors
///
/// A key that is not `<plugin ID>/<name>`, bytes that are no entry, or a key of another plugin
/// that is not shared or would be removed.
pub fn checked(
    current: &[u8],
    plugin: &str,
    key: &str,
    asked: &[u8],
) -> Result<Option<Tag>, String> {
    let owner = key
        .rsplit_once('/')
        .filter(|(owner, name)| !owner.is_empty() && !name.is_empty() && key.len() <= MAX_KEY)
        .map(|(owner, _)| owner)
        .ok_or_else(|| format!("`{key}` is not `<plugin ID>/<name>`"))?;
    let asked = if asked.is_empty() {
        None
    } else {
        let asked = decode(asked)?;
        let value = asked.get("v").cloned();
        let value = value.ok_or("an entry holds its value in `v`")?;
        if !fits(&value, MAX_DEPTH) {
            return Err(format!("a value nests at most {MAX_DEPTH} deep"));
        }
        Some((value, asked.get("s") == Some(&Tag::Byte(1))))
    };
    if owner == plugin {
        return Ok(asked.map(|(value, shared)| entry(value, shared)));
    }
    let shared = decode(current)?.get(key).is_some_and(is_shared);
    match asked {
        Some((value, _)) if shared => Ok(Some(entry(value, true))),
        _ => Err(format!(
            "`{key}` belongs to {owner}, which does not share it"
        )),
    }
}

/// The values of an owner with one key set or removed. The result is empty when none are left.
///
/// # Errors
///
/// Values that are not NBT, or more than [`MAX_OWNER`] bytes.
pub fn with(current: &[u8], key: &str, value: Option<Tag>) -> Result<Vec<u8>, String> {
    let mut all = decode(current)?;
    match value {
        Some(value) => all.insert(key.to_owned(), value),
        None => all.remove(key),
    };
    if all.is_empty() {
        return Ok(Vec::new());
    }
    let out = nbt::write_unnamed(&all);
    if out.len() > MAX_OWNER {
        return Err(format!(
            "a world, chunk, block, player or entity holds at most {MAX_OWNER} bytes"
        ));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asked(value: i64, shared: bool) -> Vec<u8> {
        match entry(Tag::Long(value), shared) {
            Tag::Compound(c) => nbt::write_unnamed(&c),
            _ => Vec::new(),
        }
    }

    fn set(current: &[u8], plugin: &str, key: &str, bytes: &[u8]) -> Result<Vec<u8>, String> {
        with(current, key, checked(current, plugin, key, bytes)?)
    }

    #[test]
    fn only_the_owner_changes_a_key_that_is_not_shared() {
        let kept = set(&[], "a:one", "a:one/x", &asked(1, false)).unwrap_or_default();
        assert!(!kept.is_empty());
        assert!(set(&kept, "a:two", "a:one/x", &asked(2, false)).is_err());
        assert!(set(&kept, "a:two", "a:one/x", &[]).is_err());
        assert!(set(&kept, "a:two", "a:one/new", &asked(2, true)).is_err());
        assert_eq!(set(&kept, "a:one", "a:one/x", &[]), Ok(Vec::new()));
    }

    #[test]
    fn another_plugin_changes_a_shared_value_but_not_its_sharing() {
        let kept = set(&[], "a:one", "a:one/x", &asked(1, true)).unwrap_or_default();
        let changed = set(&kept, "a:two", "a:one/x", &asked(2, false));
        assert_eq!(changed, set(&[], "a:one", "a:one/x", &asked(2, true)));
        assert!(set(&kept, "a:two", "a:one/x", &[]).is_err());
    }

    #[test]
    fn a_value_that_storage_could_not_read_back_is_refused() {
        let mut deep = Tag::Byte(0);
        for _ in 0..=MAX_DEPTH {
            deep = Tag::List(Vec::from([deep]));
        }
        let bytes = match entry(deep, false) {
            Tag::Compound(c) => nbt::write_unnamed(&c),
            _ => Vec::new(),
        };
        assert!(checked(&[], "a:one", "a:one/x", &bytes).is_err());
    }

    #[test]
    fn a_key_names_its_plugin_and_an_owner_has_a_limit() {
        for key in ["x", "/x", "a:one/"] {
            assert!(set(&[], "a:one", key, &asked(1, false)).is_err(), "{key}");
        }
        let big = entry(Tag::String("x".repeat(MAX_OWNER)), false);
        assert!(with(&[], "a:one/x", Some(big)).is_err());
    }
}
