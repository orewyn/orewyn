//! 4081: a salmon that is not large is medium.

use crate::protocol::NbtCompound;

use crate::storage::upgrade::block_entities::util::{is_id, str_at, text_tag};
use crate::storage::upgrade::fixer::{FixError, Fixer};

pub(crate) const FIXER: Fixer = Fixer {
    entity: Some(entity),
    ..Fixer::new(4081, "salmon size")
};

#[expect(clippy::unnecessary_wraps, reason = "a `Fixer` hook")]
fn entity(c: &mut NbtCompound) -> Result<(), FixError> {
    if is_id(c, "minecraft:salmon") && str_at(c, "type") != Some("large") {
        c.insert("type", text_tag("medium"));
    }
    Ok(())
}
