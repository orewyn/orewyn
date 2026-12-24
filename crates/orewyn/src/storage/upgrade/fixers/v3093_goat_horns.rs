//! 3093: every goat has both horns.

use crate::protocol::NbtCompound;

use crate::storage::upgrade::block_entities::util::{bool_tag, is_id};
use crate::storage::upgrade::fixer::{FixError, Fixer};

pub(crate) const FIXER: Fixer = Fixer {
    entity: Some(entity),
    ..Fixer::new(3093, "goat horns")
};

#[expect(clippy::unnecessary_wraps, reason = "a `Fixer` hook")]
fn entity(c: &mut NbtCompound) -> Result<(), FixError> {
    if is_id(c, "minecraft:goat") {
        c.insert("HasLeftHorn", bool_tag(true));
        c.insert("HasRightHorn", bool_tag(true));
    }
    Ok(())
}
