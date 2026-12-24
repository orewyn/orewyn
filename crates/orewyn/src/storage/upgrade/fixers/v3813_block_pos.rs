//! 1.20.5: block positions of beehives, end gateways, lodestone compasses, leashes and
//! mob targets become int arrays.

use crate::protocol::{Nbt, NbtCompound};

use crate::storage::upgrade::block_entities::util::{
    compound_at, int_at, is_id, rename_key, str_at,
};
use crate::storage::upgrade::fixer::{FixError, Fixer};
use crate::storage::upgrade::nbt::child;

pub(crate) const FIXER: Fixer = Fixer {
    block_entity: Some(block_entity),
    item: Some(item),
    entity: Some(entity),
    ..Fixer::new(3813, "block positions as int arrays")
};

/// Moves `{X, Y, Z}` at `from` to `[x, y, z]` at `to`.
fn position(c: &mut NbtCompound, from: &str, to: &str) {
    let Some(pos) = compound_at(c, from) else {
        return;
    };
    let (Some(x), Some(y), Some(z)) = (int_at(pos, "X"), int_at(pos, "Y"), int_at(pos, "Z")) else {
        return;
    };
    c.remove(from);
    c.insert(to, Nbt::IntArray(vec![x, y, z]));
}

#[expect(clippy::unnecessary_wraps, reason = "a `Fixer` hook")]
fn block_entity(c: &mut NbtCompound) -> Result<(), FixError> {
    match str_at(c, "id") {
        Some("minecraft:beehive") => position(c, "FlowerPos", "flower_pos"),
        Some("minecraft:end_gateway") => position(c, "ExitPortal", "exit_portal"),
        _ => {}
    }
    Ok(())
}

/// The mobs that patrol, with a `PatrolTarget`.
const PATROLLERS: &str = "witch ravager pillager illusioner evoker vindicator";

/// The entity fields with a position: the mob and the old and new key.
const FIELDS: &[(&str, &str, &str)] = &[
    ("minecraft:bee", "HivePos", "hive_pos"),
    ("minecraft:bee", "FlowerPos", "flower_pos"),
    ("minecraft:end_crystal", "BeamTarget", "beam_target"),
    (
        "minecraft:wandering_trader",
        "WanderTarget",
        "wander_target",
    ),
];

/// Renames `from` to `to`, whether or not it is a position.
fn move_position(c: &mut NbtCompound, from: &str, to: &str) {
    position(c, from, to);
    rename_key(c, from, to);
}

#[expect(clippy::unnecessary_wraps, reason = "a `Fixer` hook")]
fn entity(c: &mut NbtCompound) -> Result<(), FixError> {
    for (id, from, to) in FIELDS {
        if is_id(c, id) {
            move_position(c, from, to);
        }
    }
    let patrols = PATROLLERS
        .split_whitespace()
        .any(|m| is_id(c, &format!("minecraft:{m}")));
    if patrols {
        move_position(c, "PatrolTarget", "patrol_target");
    }
    move_position(c, "Leash", "leash");
    Ok(())
}

fn item(c: &mut NbtCompound) -> Result<(), FixError> {
    if str_at(c, "id") != Some("minecraft:compass") {
        return Ok(());
    }
    child(c, "tag", |tag| {
        position(tag, "LodestonePos", "LodestonePos");
        Ok(())
    })
}
