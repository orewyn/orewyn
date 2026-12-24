//! 4293: drop chances are one compound by slot, without the default ones.

use crate::protocol::{Nbt, NbtCompound};

use crate::storage::upgrade::block_entities::util::{list_at, number};
use crate::storage::upgrade::fixer::{FixError, Fixer};

pub(crate) const FIXER: Fixer = Fixer {
    entity: Some(entity),
    ..Fixer::new(4293, "drop chances")
};

const DEFAULT: f32 = 0.085;

#[expect(clippy::cast_possible_truncation, reason = "as Java's floatValue")]
fn float(tag: &Nbt) -> Option<f32> {
    match tag {
        Nbt::Float(v) => Some(*v),
        Nbt::Double(v) => Some(*v as f32),
        other => number(other)
            .and_then(|v| i16::try_from(v).ok())
            .map(f32::from),
    }
}

#[expect(clippy::unnecessary_wraps, reason = "a `Fixer` hook")]
fn entity(c: &mut NbtCompound) -> Result<(), FixError> {
    let mut chances = NbtCompound::new();
    for (key, slots) in [
        ("ArmorDropChances", &["feet", "legs", "chest", "head"][..]),
        ("HandDropChances", &["mainhand", "offhand"][..]),
    ] {
        for (slot, tag) in slots.iter().zip(list_at(c, key).unwrap_or_default()) {
            chances.insert(*slot, Nbt::Float(float(tag).unwrap_or(DEFAULT)));
        }
        c.remove(key);
    }
    if let Some(body) = c.remove("body_armor_drop_chance") {
        chances.insert("body", Nbt::Float(float(&body).unwrap_or(DEFAULT)));
    }
    let mut kept = NbtCompound::new();
    for (slot, value) in chances.iter() {
        if value != &Nbt::Float(DEFAULT) {
            kept.insert(slot, value.clone());
        }
    }
    if kept.iter().next().is_some() {
        c.insert("drop_chances", Nbt::Compound(kept));
    }
    Ok(())
}
