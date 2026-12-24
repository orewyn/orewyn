//! 4305: the test block's `test_block_mode` property is now `mode`.

use crate::protocol::NbtCompound;

use super::block_property;
use crate::storage::upgrade::fixer::{FixError, Fixer};
use crate::storage::upgrade::walk;

pub(crate) const FIXER: Fixer = Fixer {
    chunk: Some(chunk),
    entity: Some(entity),
    ..Fixer::new(4305, "rename the test block's mode property")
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
        "minecraft:test_block",
        ("test_block_mode", "mode"),
        |v| v,
    )
}
