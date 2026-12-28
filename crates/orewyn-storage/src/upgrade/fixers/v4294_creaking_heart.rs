//! 4294: the creaking heart's `active` property is now `creaking_heart_state`.

use crate::wire::{Nbt, NbtCompound};

use super::block_property;
use crate::storage::upgrade::fixer::{FixError, Fixer};
use crate::storage::upgrade::walk;

pub(crate) const FIXER: Fixer = Fixer {
    chunk: Some(|c| walk::block_states(c, &mut rename)),
    entity: Some(|e| walk::entity_block_states(e, FIXER.version, &mut rename)),
    ..Fixer::new(4294, "rename the creaking heart's active property")
};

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
