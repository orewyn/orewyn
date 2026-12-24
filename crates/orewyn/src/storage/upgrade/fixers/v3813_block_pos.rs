//! 1.20.5: block positions of beehives, end gateways and lodestone compasses become
//! int arrays.

use crate::protocol::{Nbt, NbtCompound};

use crate::storage::upgrade::block_entities::util::{compound_at, int_at, str_at};
use crate::storage::upgrade::fixer::{FixError, Fixer};
use crate::storage::upgrade::nbt::child;

pub(crate) const FIXER: Fixer = Fixer {
    block_entity: Some(block_entity),
    item: Some(item),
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

fn item(c: &mut NbtCompound) -> Result<(), FixError> {
    if str_at(c, "id") != Some("minecraft:compass") {
        return Ok(());
    }
    child(c, "tag", |tag| {
        position(tag, "LodestonePos", "LodestonePos");
        Ok(())
    })
}
