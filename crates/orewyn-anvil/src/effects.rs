//! The status effects and yellow hearts in the player data.

use crate::model::{Effect, EffectInstance};
use crate::wire::{Nbt, NbtCompound, NbtList};

/// How deep a file may nest the effects that wait below another one.
const HIDDEN: u8 = 16;

/// Vanilla's details of one level. A hidden one has no `id`: it is of the same effect.
fn read_effect(compound: &NbtCompound, effect: Effect, deeper: u8) -> Option<EffectInstance> {
    let byte = |key| match compound.get(key) {
        Some(Nbt::Byte(v)) => Some(*v),
        _ => None,
    };
    // Vanilla's codec leaves a duration of 0 out.
    let duration = match compound.get("duration") {
        Some(Nbt::Int(v)) => *v,
        None => 0,
        _ => return None,
    };
    let amplifier = byte("amplifier").map_or(0, i8::cast_unsigned);
    let mut out = EffectInstance::new(effect, amplifier, duration);
    out.ambient = byte("ambient") == Some(1);
    out.particles = byte("show_particles") != Some(0);
    out.icon = byte("show_icon") != Some(0);
    out.hidden = compound
        .get("hidden_effect")
        .and_then(Nbt::as_compound)
        .filter(|_| deeper > 0)
        .and_then(|c| read_effect(c, effect, deeper - 1))
        .map(Box::new);
    Some(out)
}

fn write_details(e: &EffectInstance) -> NbtCompound {
    let flag = |on| Nbt::Byte(i8::from(on));
    let mut out = NbtCompound::new();
    out.insert("amplifier", Nbt::Byte(e.amplifier.cast_signed()));
    out.insert("duration", Nbt::Int(e.duration));
    out.insert("ambient", flag(e.ambient));
    out.insert("show_particles", flag(e.particles));
    out.insert("show_icon", flag(e.icon));
    if let Some(hidden) = &e.hidden {
        out.insert("hidden_effect", Nbt::Compound(write_details(hidden)));
    }
    out
}

fn write_effect(e: &EffectInstance) -> NbtCompound {
    let mut out = write_details(e);
    out.insert("id", Nbt::String(format!("minecraft:{}", e.effect.name())));
    out
}

pub(super) fn read_active(compound: &NbtCompound) -> Option<EffectInstance> {
    let effect = Effect::from_name(compound.get("id")?.as_str()?)?;
    read_effect(compound, effect, HIDDEN)
}

/// Vanilla's `active_effects` and `AbsorptionAmount`.
pub(super) fn read_effects(root: &NbtCompound) -> (Vec<EffectInstance>, f32) {
    let effects = match root.get("active_effects") {
        Some(Nbt::List(list)) => list
            .items()
            .iter()
            .filter_map(|e| read_active(e.as_compound()?))
            .collect(),
        _ => Vec::new(),
    };
    let absorption = match root.get("AbsorptionAmount") {
        Some(Nbt::Float(v)) if v.is_finite() => v.max(0.0),
        _ => 0.0,
    };
    (effects, absorption)
}

pub(super) fn write_effects(root: &mut NbtCompound, effects: &[EffectInstance], absorption: f32) {
    if effects.is_empty() {
        root.remove("active_effects");
    } else {
        let list = effects.iter().map(|e| Nbt::Compound(write_effect(e)));
        // All items are compounds, so the list is never mixed.
        let list = NbtList::new(list.collect()).unwrap_or_default();
        root.insert("active_effects", Nbt::List(list));
    }
    root.insert("AbsorptionAmount", Nbt::Float(absorption));
}
