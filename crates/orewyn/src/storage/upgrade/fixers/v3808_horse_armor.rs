//! 3808: horses and llamas wear their armor or carpet as `body_armor_item`.

use crate::protocol::{Nbt, NbtCompound};

use crate::storage::upgrade::block_entities::util::{compound, is_id, list, list_at};
use crate::storage::upgrade::fixer::{FixError, Fixer};

pub(crate) const FIXER: Fixer = Fixer {
    entity: Some(entity),
    ..Fixer::new(3808, "horse body armor")
};

/// Sets the third entry of the list at `key`, the chest slot.
fn set_chest(c: &mut NbtCompound, key: &str, value: Nbt) {
    let Some(items) = list_at(c, key) else {
        return;
    };
    let mut items = items.to_vec();
    if let Some(chest) = items.get_mut(2) {
        *chest = value;
        c.insert(key, list(items));
    }
}

#[expect(clippy::unnecessary_wraps, reason = "a `Fixer` hook")]
fn entity(c: &mut NbtCompound) -> Result<(), FixError> {
    let horse = is_id(c, "minecraft:horse");
    let key = if horse {
        "ArmorItem"
    } else if is_id(c, "minecraft:llama") || is_id(c, "minecraft:trader_llama") {
        "DecorItem"
    } else {
        return Ok(());
    };
    let Some(armor) = c.remove(key) else {
        return Ok(());
    };
    if horse {
        set_chest(c, "ArmorItems", compound([]));
        set_chest(c, "ArmorDropChances", Nbt::Float(0.085));
    }
    c.insert("body_armor_item", armor);
    c.insert("body_armor_drop_chance", Nbt::Float(2.0));
    Ok(())
}
