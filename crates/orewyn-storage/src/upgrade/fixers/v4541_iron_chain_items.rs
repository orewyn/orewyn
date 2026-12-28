//! 1.21.9: `chain` is renamed to `iron_chain`, as an item and where items and block
//! entities name the block.

use crate::storage::upgrade::block_entities::rename;
use crate::storage::upgrade::fixer::Fixer;

pub(crate) const FIXER: Fixer = Fixer {
    block_entity: Some(|c| rename::block_entity(c, TABLE)),
    item: Some(|c| rename::item_and_blocks(c, TABLE)),
    ..Fixer::new(4541, "iron chain in items and block entities")
};

const TABLE: &[(&str, &str)] = &[("minecraft:chain", "minecraft:iron_chain")];
