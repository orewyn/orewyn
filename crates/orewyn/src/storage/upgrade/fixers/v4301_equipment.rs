//! 1.21.5: an entity's armor and hand lists become `equipment`.

use crate::protocol::{Nbt, NbtCompound};

use crate::storage::upgrade::block_entities::util::{compound_at, list_at};
use crate::storage::upgrade::fixer::{FixError, Fixer};

pub(crate) const FIXER: Fixer = Fixer {
    entity: Some(entity),
    ..Fixer::new(4301, "entity equipment")
};

#[expect(clippy::unnecessary_wraps, reason = "a `Fixer` hook")]
fn entity(c: &mut NbtCompound) -> Result<(), FixError> {
    let mut equipment = compound_at(c, "equipment").cloned().unwrap_or_default();
    for (key, slots) in [
        ("ArmorItems", &["feet", "legs", "chest", "head"][..]),
        ("HandItems", &["mainhand", "offhand"][..]),
    ] {
        for (slot, item) in slots.iter().zip(list_at(c, key).unwrap_or_default()) {
            if item.as_compound().is_some_and(|i| i.get("id").is_some()) {
                equipment.insert(*slot, item.clone());
            }
        }
        c.remove(key);
    }
    for (key, slot) in [("body_armor_item", "body"), ("saddle", "saddle")] {
        if let Some(stack) = c.remove(key) {
            equipment.insert(slot, stack);
        }
    }
    if equipment.iter().next().is_some() {
        c.insert("equipment", Nbt::Compound(equipment));
    }
    Ok(())
}
