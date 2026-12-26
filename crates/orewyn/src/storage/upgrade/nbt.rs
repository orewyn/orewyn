//! Helpers that the steps share. Unknown or unexpected data passes through unchanged.

use crate::wire::{Nbt, NbtCompound};

use crate::storage::upgrade::fixer::FixError;

/// Calls `f` for the compound at `key`, if there is one. It changes it in place: a copy
/// for each level of nested passengers grows with the square of their depth.
pub(crate) fn child(
    c: &mut NbtCompound,
    key: &str,
    f: impl FnOnce(&mut NbtCompound) -> Result<(), FixError>,
) -> Result<(), FixError> {
    match c.get_mut(key) {
        Some(Nbt::Compound(inner)) => f(inner),
        _ => Ok(()),
    }
}

/// Calls `f` for each compound in the list at `key`, if there is one.
pub(crate) fn each(
    c: &mut NbtCompound,
    key: &str,
    f: impl FnMut(&mut NbtCompound) -> Result<(), FixError>,
) -> Result<(), FixError> {
    match c.get_mut(key) {
        Some(Nbt::List(list)) => list.compounds_mut().try_for_each(f),
        _ => Ok(()),
    }
}

/// Replaces the string at `key` with its new name in `table`, if it has one.
pub(crate) fn rename_value(c: &mut NbtCompound, key: &str, table: &[(&str, &str)]) {
    let new = c
        .get(key)
        .and_then(Nbt::as_str)
        .and_then(|old| table.iter().find(|(from, _)| *from == old));
    if let Some((_, to)) = new {
        c.insert(key, Nbt::String((*to).to_owned()));
    }
}
