//! Moving a feature flag that no longer exists from `enabled_features` to `removed_features`.

use crate::protocol::{Nbt, NbtCompound};

use crate::storage::upgrade::fixer::FixError;
use crate::storage::upgrade::nbt_values::list;

fn items(c: &NbtCompound, key: &str) -> Vec<Nbt> {
    match c.get(key) {
        Some(Nbt::List(l)) => l.items().to_vec(),
        _ => Vec::new(),
    }
}

/// Removes `flag` from the `Data` compound of `level.dat`.
pub(super) fn remove(level: &mut NbtCompound, flag: &str) -> Result<(), FixError> {
    let enabled = items(level, "enabled_features");
    let (gone, kept): (Vec<_>, Vec<_>) =
        enabled.into_iter().partition(|f| f.as_str() == Some(flag));
    if gone.is_empty() {
        return Ok(());
    }
    level.insert("enabled_features", list("enabled_features", kept)?);
    let mut removed = items(level, "removed_features");
    removed.extend(gone);
    level.insert("removed_features", list("removed_features", removed)?);
    Ok(())
}
