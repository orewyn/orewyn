//! 3692: the block `grass` is now `short_grass`. The item is renamed by the item step.

use crate::storage::upgrade::fixer::Fixer;
use crate::storage::upgrade::walk;

const TABLE: &[(&str, &str)] = &[("minecraft:grass", "minecraft:short_grass")];

pub(crate) const FIXER: Fixer = Fixer {
    chunk: Some(|c| walk::rename_blocks(c, TABLE)),
    level: Some(|root| walk::data(root, |d| walk::rename_flat_layers(d, TABLE))),
    block_entity: Some(|e| walk::rename_block_entity_blocks(e, TABLE)),
    entity: Some(|e| walk::rename_entity_blocks(e, FIXER.version, TABLE)),
    ..Fixer::new(3692, "rename the block grass to short_grass")
};
