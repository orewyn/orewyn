//! 4424: locator bar icons name their style.

use crate::protocol::NbtCompound;

use crate::storage::upgrade::block_entities::util::text_tag;
use crate::storage::upgrade::fixer::{FixError, Fixer};
use crate::storage::upgrade::nbt::child;

pub(crate) const FIXER: Fixer = Fixer {
    entity: Some(entity),
    ..Fixer::new(4424, "locator bar icon style")
};

fn entity(c: &mut NbtCompound) -> Result<(), FixError> {
    child(c, "locator_bar_icon", |icon| {
        icon.insert("style", text_tag("minecraft:default"));
        Ok(())
    })
}
