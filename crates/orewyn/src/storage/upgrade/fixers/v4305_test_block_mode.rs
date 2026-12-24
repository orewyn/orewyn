//! 4305: the test block's `test_block_mode` property is now `mode`.

use crate::protocol::NbtCompound;

use super::block_property;
use crate::storage::upgrade::fixer::{FixError, Fixer};

pub(crate) const FIXER: Fixer = Fixer {
    chunk: Some(chunk),
    ..Fixer::new(4305, "rename the test block's mode property")
};

fn chunk(chunk: &mut NbtCompound) -> Result<(), FixError> {
    block_property::rename(
        chunk,
        "minecraft:test_block",
        ("test_block_mode", "mode"),
        |v| v,
    )
}
