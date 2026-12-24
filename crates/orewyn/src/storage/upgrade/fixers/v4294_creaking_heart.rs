//! 4294: the creaking heart's `active` property is now `creaking_heart_state`.

use crate::protocol::{Nbt, NbtCompound};

use super::block_property;
use crate::storage::upgrade::fixer::{FixError, Fixer};

pub(crate) const FIXER: Fixer = Fixer {
    chunk: Some(chunk),
    ..Fixer::new(4294, "rename the creaking heart's active property")
};

fn chunk(chunk: &mut NbtCompound) -> Result<(), FixError> {
    block_property::rename(
        chunk,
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
