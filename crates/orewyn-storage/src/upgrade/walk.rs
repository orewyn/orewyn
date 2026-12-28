//! The places in a chunk, `level.dat` or block entity where block states and block names are.
//! The steps that rename blocks or their properties go through these walkers.

use crate::wire::{Nbt, NbtCompound};

use crate::storage::upgrade::fixer::FixError;
use crate::storage::upgrade::nbt::{child, each, rename_value};
use crate::storage::upgrade::nbt_values::values;

/// Calls `f` for every block state of a chunk: section palettes and structure pieces.
pub(crate) fn block_states(
    chunk: &mut NbtCompound,
    f: &mut dyn FnMut(&mut NbtCompound) -> Result<(), FixError>,
) -> Result<(), FixError> {
    each(chunk, "sections", |s| {
        child(s, "block_states", |b| each(b, "palette", &mut *f))
    })?;
    child(chunk, "structures", |s| {
        values(s, "starts", |start| {
            each(start, "Children", |piece| {
                for key in ["CA", "CB", "CC", "CD"] {
                    child(piece, key, &mut *f)?;
                }
                Ok(())
            })
        })
    })
}

/// The block state that a block entity holds: the block that a piston moves.
pub(crate) fn entity_block_state(
    entity: &mut NbtCompound,
    f: impl FnOnce(&mut NbtCompound) -> Result<(), FixError>,
) -> Result<(), FixError> {
    let id = entity.get("id").and_then(Nbt::as_str);
    if id == Some("minecraft:piston") {
        child(entity, "blockState", f)
    } else {
        Ok(())
    }
}

/// The first step for which the particle of an area effect cloud is `custom_particle`;
/// vanilla leaves an older `Particle` alone from then on.
const CUSTOM_PARTICLE_SINCE: i32 = 4420;

/// Calls `f` for every block state that an entity holds, in the step to `version`.
pub(crate) fn entity_block_states(
    entity: &mut NbtCompound,
    version: i32,
    f: &mut dyn FnMut(&mut NbtCompound) -> Result<(), FixError>,
) -> Result<(), FixError> {
    for key in [
        "inBlockState",
        "DisplayState",
        "carriedBlockState",
        "block_state",
        "BlockState",
    ] {
        child(entity, key, &mut *f)?;
    }
    let particle = if version < CUSTOM_PARTICLE_SINCE {
        "Particle"
    } else {
        "custom_particle"
    };
    child(entity, particle, |p| child(p, "block_state", &mut *f))
}

/// [`rename_blocks`] for the block states of an entity.
pub(crate) fn rename_entity_blocks(
    entity: &mut NbtCompound,
    version: i32,
    table: &[(&str, &str)],
) -> Result<(), FixError> {
    entity_block_states(entity, version, &mut |state| {
        rename_value(state, "Name", table);
        Ok(())
    })
}

/// [`rename_blocks`] for the block state that a block entity holds.
pub(crate) fn rename_block_entity_blocks(
    entity: &mut NbtCompound,
    table: &[(&str, &str)],
) -> Result<(), FixError> {
    entity_block_state(entity, |state| {
        rename_value(state, "Name", table);
        Ok(())
    })
}

/// Renames blocks in a chunk, for the steps before 5006 (`Name` in block states).
pub(crate) fn rename_blocks(
    chunk: &mut NbtCompound,
    table: &[(&str, &str)],
) -> Result<(), FixError> {
    block_states(chunk, &mut |state| {
        rename_value(state, "Name", table);
        Ok(())
    })?;
    each(chunk, "block_ticks", |tick| {
        rename_value(tick, "i", table);
        Ok(())
    })
}

/// Renames the blocks of flat world layers in the `Data` compound of `level.dat`.
pub(crate) fn rename_flat_layers(
    level: &mut NbtCompound,
    table: &[(&str, &str)],
) -> Result<(), FixError> {
    generators(level, |generator| {
        child(generator, "settings", |settings| {
            each(settings, "layers", |layer| {
                rename_value(layer, "block", table);
                Ok(())
            })
        })
    })
}

/// Calls `f` for the generator of each dimension in `WorldGenSettings`.
pub(crate) fn generators(
    level: &mut NbtCompound,
    mut f: impl FnMut(&mut NbtCompound) -> Result<(), FixError>,
) -> Result<(), FixError> {
    child(level, "WorldGenSettings", |w| {
        values(w, "dimensions", |d| child(d, "generator", &mut f))
    })
}

/// Calls `f` for the `Data` compound of the root of `level.dat`.
pub(crate) fn data(
    root: &mut NbtCompound,
    f: impl FnOnce(&mut NbtCompound) -> Result<(), FixError>,
) -> Result<(), FixError> {
    child(root, "Data", f)
}
