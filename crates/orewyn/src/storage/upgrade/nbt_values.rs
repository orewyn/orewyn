//! Reading and building NBT values the way vanilla's fixers do: numbers of any width,
//! names with or without the `minecraft:` namespace.

use crate::protocol::{Nbt, NbtCompound, NbtList};

use crate::storage::upgrade::fixer::FixError;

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

/// A boolean as NBT stores it.
pub(crate) fn boolean(v: bool) -> Nbt {
    Nbt::Byte(i8::from(v))
}

/// The `Double` at `key` (a `Float` widens), or `default`.
pub(crate) fn double_or(c: &NbtCompound, key: &str, default: f64) -> f64 {
    match c.get(key) {
        Some(Nbt::Double(v)) => *v,
        Some(Nbt::Float(v)) => f64::from(*v),
        _ => default,
    }
}

/// `name` with a namespace.
pub(crate) fn namespaced(name: &str) -> String {
    if name.contains(':') {
        name.to_owned()
    } else {
        format!("minecraft:{name}")
    }
}

/// The namespaced string at `key`, or `default`.
pub(crate) fn name_or(c: &NbtCompound, key: &str, default: &str) -> String {
    namespaced(c.get(key).and_then(Nbt::as_str).unwrap_or(default))
}

/// Moves the value at `from` to `to`, if there is one.
pub(crate) fn rename_key(c: &mut NbtCompound, from: &str, to: &str) {
    if let Some(v) = c.remove(from) {
        c.insert(to, v);
    }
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
    crate::storage::upgrade::nbt::child(c, key, |map| {
        let names: Vec<String> = map.iter().map(|(n, _)| n.to_owned()).collect();
        for name in names {
            crate::storage::upgrade::nbt::child(map, &name, &mut f)?;
        }
        Ok(())
    })
}
