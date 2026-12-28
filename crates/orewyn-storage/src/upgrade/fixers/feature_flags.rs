//! Moving a feature flag that no longer exists from `enabled_features` to `removed_features`.

use crate::wire::NbtCompound;

use crate::storage::upgrade::block_entities::util::list_at;
use crate::storage::upgrade::fixer::FixError;
use crate::storage::upgrade::nbt_values::list;

/// Removes `flag` from the `Data` compound of `level.dat`.
pub(super) fn remove(level: &mut NbtCompound, flag: &str) -> Result<(), FixError> {
    let items = |c: &NbtCompound, key: &str| list_at(c, key).unwrap_or_default().to_vec();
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
