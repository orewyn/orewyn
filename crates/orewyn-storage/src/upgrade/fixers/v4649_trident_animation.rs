//! The `spear` use animation of tridents is renamed to `trident`.

use orewyn_protocol::NbtCompound;

use crate::upgrade::block_entities::util::{str_at, text_tag};
use crate::upgrade::fixer::{FixError, Fixer};
use crate::upgrade::nbt::child;

pub(crate) const FIXER: Fixer = Fixer {
    item: Some(item),
    ..Fixer::new(4649, "trident use animation")
};

fn item(c: &mut NbtCompound) -> Result<(), FixError> {
    child(c, "components", |m| {
        child(m, "minecraft:consumable", |consumable| {
            // Not an id, so it has no namespace.
            if str_at(consumable, "animation") == Some("spear") {
                consumable.insert("animation", text_tag("trident"));
            }
            Ok(())
        })
    })
}
