//! An unfilled buried treasure map is named after its item.

use crate::protocol::NbtCompound;

use crate::storage::upgrade::block_entities::util::{str_at, text_tag};
use crate::storage::upgrade::fixer::{FixError, Fixer};
use crate::storage::upgrade::nbt::child;

use super::v5008_explorer_maps::translate_of;

pub(crate) const FIXER: Fixer = Fixer {
    item: Some(item),
    ..Fixer::new(5016, "unfilled buried treasure map name")
};

fn item(c: &mut NbtCompound) -> Result<(), FixError> {
    if str_at(c, "id") != Some("minecraft:map") {
        return Ok(());
    }
    child(c, "components", |m| {
        if translate_of(m) == Some("filled_map.buried_treasure") {
            child(m, "minecraft:item_name", |name| {
                name.insert("translate", text_tag("item.minecraft.buried_treasure_map"));
                Ok(())
            })?;
        }
        Ok(())
    })
}
