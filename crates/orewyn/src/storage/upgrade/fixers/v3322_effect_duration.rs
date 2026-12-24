//! 3322: the darkness effect counts the ticks it was active, not when it changed.

use crate::protocol::{Nbt, NbtCompound};

use crate::storage::upgrade::block_entities::util::{int_at, str_at};
use crate::storage::upgrade::fixer::{FixError, Fixer};
use crate::storage::upgrade::nbt::{child, each};

pub(crate) const FIXER: Fixer = Fixer {
    item: Some(item),
    entity: Some(entity),
    ..Fixer::new(3322, "effect factor data")
};

fn effect(effect: &mut NbtCompound) -> Result<(), FixError> {
    let duration = int_at(effect, "Duration").unwrap_or(-1);
    child(effect, "FactorCalculationData", |data| {
        let changed = int_at(data, "effect_changed_timestamp").unwrap_or(-1);
        data.remove("effect_changed_timestamp");
        data.insert("ticks_active", Nbt::Int(changed.wrapping_sub(duration)));
        Ok(())
    })
}

fn entity(c: &mut NbtCompound) -> Result<(), FixError> {
    for key in ["Effects", "ActiveEffects", "CustomPotionEffects"] {
        each(c, key, effect)?;
    }
    Ok(())
}

fn item(c: &mut NbtCompound) -> Result<(), FixError> {
    if !matches!(
        str_at(c, "id"),
        Some(
            "minecraft:potion"
                | "minecraft:splash_potion"
                | "minecraft:lingering_potion"
                | "minecraft:tipped_arrow"
        )
    ) {
        return Ok(());
    }
    child(c, "tag", |tag| each(tag, "CustomPotionEffects", effect))
}
