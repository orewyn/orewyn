//! 4305: the test block's `test_block_mode` property is now `mode`.

use crate::wire::NbtCompound;

use super::block_property;
use crate::storage::upgrade::fixer::{FixError, Fixer};
use crate::storage::upgrade::walk;

pub(crate) const FIXER: Fixer = Fixer {
    chunk: Some(|c| walk::block_states(c, &mut rename)),
    entity: Some(|e| walk::entity_block_states(e, FIXER.version, &mut rename)),
    ..Fixer::new(4305, "rename the test block's mode property")
};

fn rename(state: &mut NbtCompound) -> Result<(), FixError> {
    block_property::apply(
        state,
        "minecraft:test_block",
        ("test_block_mode", "mode"),
        |v| v,
    )
}
