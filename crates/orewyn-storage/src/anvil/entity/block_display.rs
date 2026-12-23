//! Block displays.

use orewyn_protocol::{Nbt, NbtCompound};

use super::Display;
use super::fields::{Fields, put};

/// A block display.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BlockDisplay {
    /// The fields of every display.
    pub display: Display,
    /// The block state: a bare block name, or `{id, properties}`.
    pub block_state: Option<Nbt>,
}

impl BlockDisplay {
    pub(super) fn read(fields: &mut Fields<'_>) -> Self {
        Self {
            display: Display::read(fields),
            block_state: fields.take("block_state"),
        }
    }

    pub(super) fn write(&self, out: &mut NbtCompound) {
        self.display.write(out);
        put(out, "block_state", self.block_state.as_ref());
    }
}
