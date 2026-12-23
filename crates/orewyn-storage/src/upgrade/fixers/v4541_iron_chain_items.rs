//! 1.21.9: `chain` is renamed to `iron_chain`, as an item and where items and block
//! entities name the block.

use orewyn_protocol::NbtCompound;

use crate::upgrade::block_entities::rename;
use crate::upgrade::fixer::{FixError, Fixer};

pub(crate) const FIXER: Fixer = Fixer {
    block_entity: Some(block_entity),
    item: Some(item),
    ..Fixer::new(4541, "iron chain in items and block entities")
};

const TABLE: &[(&str, &str)] = &[("minecraft:chain", "minecraft:iron_chain")];

#[expect(clippy::unnecessary_wraps, reason = "a `Fixer` hook")]
fn block_entity(c: &mut NbtCompound) -> Result<(), FixError> {
    rename::pot_sherds(c, TABLE);
    rename::final_state(c, TABLE);
    Ok(())
}

fn item(c: &mut NbtCompound) -> Result<(), FixError> {
    rename::item(c, TABLE)?;
    rename::item_blocks(c, TABLE)
}
