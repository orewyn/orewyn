//! The potion components of an item.

use crate::effects::read_active;
use crate::model::item::PotionContents;
use crate::wire::Nbt;

use super::decode;

const CONTENTS: &str = "minecraft:potion_contents";
const SCALE: &str = "minecraft:potion_duration_scale";
const OMINOUS: &str = "minecraft:ominous_bottle_amplifier";
/// The highest level of an ominous bottle, less one.
const MAX_OMINOUS: u8 = 4;
/// An item comes from a client, so its custom effects are limited.
const MAX_CUSTOM: usize = 32;

/// The contents that a `potion_contents` value states.
pub(crate) fn contents(value: &Nbt) -> PotionContents {
    // Vanilla's codec also reads a potion written as its name alone.
    let Some(all) = value.as_compound() else {
        return PotionContents {
            potion: value.as_str().map(str::to_owned),
            ..PotionContents::default()
        };
    };
    let custom_effects = match all.get("custom_effects") {
        Some(Nbt::List(list)) => list
            .items()
            .iter()
            .take(MAX_CUSTOM)
            .filter_map(|e| read_active(e.as_compound()?))
            .collect(),
        _ => Vec::new(),
    };
    let custom_color = match all.get("custom_color") {
        Some(Nbt::Int(v)) => Some(v.cast_unsigned()),
        _ => None,
    };
    PotionContents {
        potion: all.get("potion").and_then(Nbt::as_str).map(str::to_owned),
        custom_effects,
        custom_color,
        duration_scale: None,
    }
}

pub(super) fn potion(components: &[u8]) -> PotionContents {
    let all = decode(components);
    let mut out = all.get(CONTENTS).map(contents).unwrap_or_default();
    out.duration_scale = match all.get(SCALE) {
        Some(Nbt::Float(v)) if v.is_finite() => Some(v.max(0.0)),
        _ => None,
    };
    out
}

/// Zero without the component, as an ominous bottle's own is.
pub(super) fn ominous_amplifier(components: &[u8]) -> u8 {
    match decode(components).get(OMINOUS) {
        Some(Nbt::Int(v)) => u8::try_from(*v).map_or(0, |v| v.min(MAX_OMINOUS)),
        _ => 0,
    }
}
