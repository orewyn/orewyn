//! 1.21.2: the ominous banner is uncommon, and its name is a translation.

use crate::protocol::NbtCompound;

use crate::storage::upgrade::block_entities::text::{translatable_json, translate_key};
use crate::storage::upgrade::block_entities::util::{str_at, text_tag};
use crate::storage::upgrade::fixer::{FixError, Fixer};
use crate::storage::upgrade::nbt::child;

use super::v3825_item_names::OMINOUS_BANNER;

pub(crate) const FIXER: Fixer = Fixer {
    block_entity: Some(block_entity),
    item: Some(item),
    ..Fixer::new(4054, "ominous banner rarity")
};

#[expect(clippy::unnecessary_wraps, reason = "a `Fixer` hook")]
fn components(m: &mut NbtCompound) -> Result<(), FixError> {
    let key = str_at(m, "minecraft:item_name").and_then(translate_key);
    if key.as_deref() == Some(OMINOUS_BANNER) {
        m.insert("minecraft:rarity", text_tag("uncommon"));
        m.insert(
            "minecraft:item_name",
            text_tag(translatable_json(OMINOUS_BANNER)),
        );
    }
    Ok(())
}

fn block_entity(c: &mut NbtCompound) -> Result<(), FixError> {
    if str_at(c, "id") == Some("minecraft:banner") {
        child(c, "components", components)?;
    }
    Ok(())
}

fn item(c: &mut NbtCompound) -> Result<(), FixError> {
    if str_at(c, "id") == Some("minecraft:white_banner") {
        child(c, "components", components)?;
    }
    Ok(())
}
