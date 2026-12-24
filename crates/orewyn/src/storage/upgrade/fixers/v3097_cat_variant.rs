//! 3097: the cat variant `british` is now `british_shorthair`.

use crate::protocol::NbtCompound;

use crate::storage::upgrade::block_entities::util::{is_id, str_at, text_tag};
use crate::storage::upgrade::fixer::{FixError, Fixer};

pub(crate) const FIXER: Fixer = Fixer {
    entity: Some(entity),
    ..Fixer::new(3097, "british shorthair cats")
};

#[expect(clippy::unnecessary_wraps, reason = "a `Fixer` hook")]
fn entity(c: &mut NbtCompound) -> Result<(), FixError> {
    if is_id(c, "minecraft:cat") && str_at(c, "variant") == Some("minecraft:british") {
        c.insert("variant", text_tag("minecraft:british_shorthair"));
    }
    Ok(())
}
