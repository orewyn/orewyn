//! The components of an item that give effects: a potion's and a suspicious stew's.

use crate::effects::read_active;
use crate::model::item::PotionContents;
use crate::model::{Effect, EffectInstance};
use crate::wire::Nbt;

use super::decode;

const CONTENTS: &str = "minecraft:potion_contents";
const SCALE: &str = "minecraft:potion_duration_scale";
const STEW: &str = "minecraft:suspicious_stew_effects";
/// The ticks of a stew effect that states none.
const STEW_TICKS: i32 = 160;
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

pub(super) fn stew_effects(components: &[u8]) -> Vec<EffectInstance> {
    let all = decode(components);
    let Some(Nbt::List(list)) = all.get(STEW) else {
        return Vec::new();
    };
    let entries = list.items().iter().take(MAX_CUSTOM);
    entries
        .filter_map(|e| {
            let entry = e.as_compound()?;
            let effect = Effect::from_name(entry.get("id")?.as_str()?)?;
            let ticks = match entry.get("duration") {
                Some(Nbt::Int(v)) => *v,
                _ => STEW_TICKS,
            };
            Some(EffectInstance::new(effect, 0, ticks))
        })
        .collect()
}
