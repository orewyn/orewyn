//! Reading and building NBT values the way vanilla's fixers do: numbers of any width,
//! names with or without the `minecraft:` namespace.

use crate::wire::{Nbt, NbtCompound, NbtList};

use crate::storage::upgrade::block_entities::util::ensure_namespaced;
use crate::storage::upgrade::fixer::FixError;
use crate::storage::upgrade::nbt::child;

/// The number at `key`, of any integer width. Fixers read it with a default.
pub(crate) fn int(c: &NbtCompound, key: &str) -> Option<i64> {
    match c.get(key)? {
        Nbt::Byte(v) => Some(i64::from(*v)),
        Nbt::Short(v) => Some(i64::from(*v)),
        Nbt::Int(v) => Some(i64::from(*v)),
        Nbt::Long(v) => Some(*v),
        _ => None,
    }
}

/// The number at `key` as an `Int`, or `default`.
pub(crate) fn int_or(c: &NbtCompound, key: &str, default: i32) -> i32 {
    int(c, key)
        .and_then(|v| i32::try_from(v).ok())
        .unwrap_or(default)
}

/// Whether the number at `key` is not zero; `false` if there is none.
pub(crate) fn flag(c: &NbtCompound, key: &str) -> bool {
    int(c, key).is_some_and(|v| v != 0)
}

/// The `Double` at `key` (a `Float` widens), or `default`.
pub(crate) fn double_or(c: &NbtCompound, key: &str, default: f64) -> f64 {
    match c.get(key) {
        Some(Nbt::Double(v)) => *v,
        Some(Nbt::Float(v)) => f64::from(*v),
        _ => default,
    }
}

/// The namespaced string at `key`, or `default`.
pub(crate) fn name_or(c: &NbtCompound, key: &str, default: &str) -> String {
    ensure_namespaced(c.get(key).and_then(Nbt::as_str).unwrap_or(default))
}

/// A list of `items`, which have to be of one type.
pub(crate) fn list(key: &str, items: Vec<Nbt>) -> Result<Nbt, FixError> {
    NbtList::new(items)
        .map(Nbt::List)
        .map_err(|e| FixError::new(key, e.to_string()))
}

/// Calls `f` for each compound that is a value of the compound at `key`.
pub(crate) fn values(
    c: &mut NbtCompound,
    key: &str,
    mut f: impl FnMut(&mut NbtCompound) -> Result<(), FixError>,
) -> Result<(), FixError> {
    child(c, key, |map| {
        let names: Vec<String> = map.iter().map(|(n, _)| n.to_owned()).collect();
        for name in names {
            child(map, &name, &mut f)?;
        }
        Ok(())
    })
}
