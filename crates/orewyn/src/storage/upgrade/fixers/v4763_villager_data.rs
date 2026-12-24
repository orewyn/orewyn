//! 4763: the data of existing villagers is final.

use crate::protocol::NbtCompound;

use crate::storage::upgrade::block_entities::util::{bool_tag, is_id};
use crate::storage::upgrade::fixer::{FixError, Fixer};

pub(crate) const FIXER: Fixer = Fixer {
    entity: Some(entity),
    ..Fixer::new(4763, "villager data finalized")
};

#[expect(clippy::unnecessary_wraps, reason = "a `Fixer` hook")]
fn entity(c: &mut NbtCompound) -> Result<(), FixError> {
    if is_id(c, "minecraft:villager") || is_id(c, "minecraft:zombie_villager") {
        c.insert("VillagerDataFinalized", bool_tag(true));
    }
    Ok(())
}
