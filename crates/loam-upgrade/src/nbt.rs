//! Helpers that the steps share. Unknown or unexpected data passes through unchanged.

use loam_protocol::{Nbt, NbtCompound, NbtList};

use crate::fixer::FixError;

/// Calls `f` for the compound at `key`, if there is one.
pub(crate) fn child(
    c: &mut NbtCompound,
    key: &str,
    f: impl FnOnce(&mut NbtCompound) -> Result<(), FixError>,
) -> Result<(), FixError> {
    let Some(Nbt::Compound(inner)) = c.get(key) else {
        return Ok(());
    };
    let mut inner = inner.clone();
    f(&mut inner)?;
    c.insert(key, Nbt::Compound(inner));
    Ok(())
}

/// Calls `f` for each compound in the list at `key`, if there is one.
pub(crate) fn each(
    c: &mut NbtCompound,
    key: &str,
    mut f: impl FnMut(&mut NbtCompound) -> Result<(), FixError>,
) -> Result<(), FixError> {
    let Some(Nbt::List(list)) = c.get(key) else {
        return Ok(());
    };
    let mut items = list.items().to_vec();
    for item in &mut items {
        if let Nbt::Compound(inner) = item {
            f(inner)?;
        }
    }
    let list = NbtList::new(items).map_err(|e| FixError::new(key, e.to_string()))?;
    c.insert(key, Nbt::List(list));
    Ok(())
}

#[expect(dead_code, reason = "the rename steps use it; drop this then")]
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
