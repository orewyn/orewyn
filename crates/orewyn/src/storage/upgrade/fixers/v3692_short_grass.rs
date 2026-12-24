//! 3692: the block `grass` is now `short_grass`. The item is renamed by the item step.

use crate::protocol::NbtCompound;

use crate::storage::upgrade::fixer::{FixError, Fixer};
use crate::storage::upgrade::walk;

const TABLE: &[(&str, &str)] = &[("minecraft:grass", "minecraft:short_grass")];

pub(crate) const FIXER: Fixer = Fixer {
    chunk: Some(|c| walk::rename_blocks(c, TABLE)),
    level: Some(|root| walk::data(root, |d| walk::rename_flat_layers(d, TABLE))),
    block_entity: Some(piston),
    entity: Some(entity),
    ..Fixer::new(3692, "rename the block grass to short_grass")
};

fn entity(entity: &mut NbtCompound) -> Result<(), FixError> {
    walk::rename_entity_blocks(entity, FIXER.version, TABLE)
}

fn piston(entity: &mut NbtCompound) -> Result<(), FixError> {
    walk::entity_block_state(entity, |state| {
        crate::storage::upgrade::nbt::rename_value(state, "Name", TABLE);
        Ok(())
    })
}
