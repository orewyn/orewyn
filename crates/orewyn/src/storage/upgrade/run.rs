//! Applies the steps newer than the data, in `DataVersion` order, to one compound.

use crate::protocol::NbtCompound;
use orewyn_shared::world::provider::{
    UPGRADE_BLOCK_ENTITY, UPGRADE_CHUNK, UPGRADE_ENTITIES, UPGRADE_LEVEL,
};

use crate::storage::upgrade::fixer::{Apply, FixError, Fixer};
use crate::storage::upgrade::nbt::each;
use crate::storage::upgrade::{OLDEST, UpgradeError, block_entities};

/// Upgrades `data` of `kind` from the step after `from` up to and including `to`.
pub(crate) fn run(
    fixers: &[Fixer],
    kind: &str,
    from: i32,
    to: i32,
    data: &mut NbtCompound,
) -> Result<(), UpgradeError> {
    if from < OLDEST {
        return Err(UpgradeError::TooOld { found: from });
    }
    let kinds = [
        UPGRADE_CHUNK,
        UPGRADE_LEVEL,
        UPGRADE_BLOCK_ENTITY,
        UPGRADE_ENTITIES,
    ];
    if !kinds.contains(&kind) {
        return Err(UpgradeError::Kind(kind.to_owned()));
    }
    for fixer in fixers
        .iter()
        .filter(|f| f.version > from && f.version <= to)
    {
        step(fixer, kind, data).map_err(|source| UpgradeError::Step {
            version: fixer.version,
            name: fixer.name,
            source,
        })?;
    }
    Ok(())
}

fn call(hook: Option<Apply>, data: &mut NbtCompound) -> Result<(), FixError> {
    hook.map_or(Ok(()), |f| f(data))
}

fn step(fixer: &Fixer, kind: &str, data: &mut NbtCompound) -> Result<(), FixError> {
    match kind {
        UPGRADE_CHUNK => {
            call(fixer.chunk, data)?;
            each(data, "block_entities", |e| block_entities::apply(fixer, e))?;
            // `entities` is in proto chunks; `orewyn:entities` carries entity data in
            // the chunk, as slime files do.
            for key in ["entities", "orewyn:entities"] {
                each(data, key, |e| block_entities::apply_entity(fixer, e))?;
            }
            Ok(())
        }
        UPGRADE_ENTITIES => each(data, "Entities", |e| block_entities::apply_entity(fixer, e)),
        UPGRADE_LEVEL => call(fixer.level, data),
        _ => block_entities::apply(fixer, data),
    }
}
