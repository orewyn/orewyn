//! 4541: the block `chain` is now `iron_chain`. The item is renamed by the item step.

use crate::storage::upgrade::fixer::Fixer;
use crate::storage::upgrade::walk;

const TABLE: &[(&str, &str)] = &[("minecraft:chain", "minecraft:iron_chain")];

pub(crate) const FIXER: Fixer = Fixer {
    chunk: Some(|c| walk::rename_blocks(c, TABLE)),
    level: Some(|root| walk::data(root, |d| walk::rename_flat_layers(d, TABLE))),
    block_entity: Some(|e| walk::rename_block_entity_blocks(e, TABLE)),
    entity: Some(|e| walk::rename_entity_blocks(e, FIXER.version, TABLE)),
    ..Fixer::new(4541, "rename the block chain to iron_chain")
};
