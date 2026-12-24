//! Components that relied on a default sound now name it.

use crate::protocol::NbtCompound;

use crate::storage::upgrade::block_entities::util::text_tag;
use crate::storage::upgrade::fixer::{FixError, Fixer};
use crate::storage::upgrade::nbt::child;

pub(crate) const FIXER: Fixer = Fixer {
    item: Some(item),
    ..Fixer::new(5125, "default component sounds")
};

fn default_to(c: &mut NbtCompound, key: &str, sound: &str) {
    if c.get(key).is_none() {
        c.insert(key, text_tag(sound));
    }
}

fn item(c: &mut NbtCompound) -> Result<(), FixError> {
    child(c, "components", |m| {
        child(m, "minecraft:consumable", |consumable| {
            default_to(consumable, "sound", "minecraft:entity.generic.eat");
            Ok(())
        })?;
        child(m, "minecraft:equippable", |e| {
            default_to(e, "equip_sound", "minecraft:item.armor.equip_generic");
            default_to(e, "shearing_sound", "minecraft:item.shears.snip");
            Ok(())
        })
    })
}
