//! 4294: the creaking heart's `active` property is now `creaking_heart_state`.

use crate::protocol::{Nbt, NbtCompound};

use super::block_property;
use crate::storage::upgrade::fixer::{FixError, Fixer};
use crate::storage::upgrade::walk;

pub(crate) const FIXER: Fixer = Fixer {
    chunk: Some(chunk),
    entity: Some(entity),
    ..Fixer::new(4294, "rename the creaking heart's active property")
};

fn chunk(chunk: &mut NbtCompound) -> Result<(), FixError> {
    walk::block_states(chunk, &mut rename)
}

fn entity(entity: &mut NbtCompound) -> Result<(), FixError> {
    walk::entity_block_states(entity, FIXER.version, &mut rename)
}

fn rename(state: &mut NbtCompound) -> Result<(), FixError> {
    block_property::apply(
        state,
        "minecraft:creaking_heart",
        ("active", "creaking_heart_state"),
        |v| {
            let new = if v.as_str() == Some("true") {
                "awake"
            } else {
                "uprooted"
            };
            Nbt::String(new.to_owned())
        },
    )
}
