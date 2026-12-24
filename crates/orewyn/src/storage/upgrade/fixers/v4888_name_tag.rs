//! The `nameplate_distance` attribute is renamed to `name_tag_distance`.

use crate::protocol::NbtCompound;

use crate::storage::upgrade::block_entities::util::ensure_namespaced;
use crate::storage::upgrade::fixer::{FixError, Fixer};

use super::v4055_attribute_ids::{entity_attributes, item_attributes};

pub(crate) const FIXER: Fixer = Fixer {
    block_entity: Some(|_| Ok(())),
    item: Some(item),
    ..Fixer::new(4888, "name tag distance attribute")
};

fn rename(id: &str) -> String {
    let id = ensure_namespaced(id);
    if id == "minecraft:nameplate_distance" {
        "minecraft:name_tag_distance".to_owned()
    } else {
        id
    }
}

fn item(c: &mut NbtCompound) -> Result<(), FixError> {
    item_attributes(c, rename)
}

pub(crate) fn entity(c: &mut NbtCompound) -> Result<(), FixError> {
    entity_attributes(c, rename)
}
