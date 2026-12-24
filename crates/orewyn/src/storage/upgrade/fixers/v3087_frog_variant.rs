//! 3087: a frog's numbered `Variant` becomes the named `variant`.

use crate::protocol::NbtCompound;

use crate::storage::upgrade::block_entities::util::{is_id, number, text_tag};
use crate::storage::upgrade::fixer::{FixError, Fixer};

pub(crate) const FIXER: Fixer = Fixer {
    entity: Some(entity),
    ..Fixer::new(3087, "frog variants")
};

#[expect(clippy::unnecessary_wraps, reason = "a `Fixer` hook")]
fn entity(c: &mut NbtCompound) -> Result<(), FixError> {
    if !is_id(c, "minecraft:frog") {
        return Ok(());
    }
    if let Some(mut value) = c.remove("Variant") {
        let name = match number(&value) {
            Some(0) => Some("minecraft:temperate"),
            Some(1) => Some("minecraft:warm"),
            Some(2) => Some("minecraft:cold"),
            _ => None,
        };
        if let Some(name) = name {
            value = text_tag(name);
        }
        c.insert("variant", value);
    }
    Ok(())
}
