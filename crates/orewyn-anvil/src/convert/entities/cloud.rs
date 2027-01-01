//! The fields of vanilla's area effect cloud.
//!
//! `ponytail:` one with a `custom_particle` other than the breath of a dragon does not run, and
//! `DurationOnUse` is not read. Upgrade path: keep both with the cloud.

use crate::wire::{Nbt, NbtCompound};
use orewyn_shared::world::{SavedCloud, SavedEffect};

use super::compound::{owner, uuid_ints};
use crate::effects::write_effects;
use crate::items::potion::contents as potion_contents;
use crate::model::EffectInstance;

const PARTICLE: &str = "custom_particle";
const BREATH: &str = "minecraft:dragon_breath";
const CONTENTS: &str = "potion_contents";
const SCALE: &str = "potion_duration_scale";
/// Vanilla's waits of a cloud that states none.
const WAIT: i32 = 20;
/// Vanilla keeps a radius within this.
const WIDEST: f32 = 32.0;

fn int(c: &NbtCompound, key: &str, default: i32) -> i32 {
    match c.get(key) {
        Some(Nbt::Int(v)) => *v,
        _ => default,
    }
}

fn float(c: &NbtCompound, key: &str, default: f32) -> f32 {
    match c.get(key) {
        Some(Nbt::Float(v)) if v.is_finite() => *v,
        _ => default,
    }
}

/// What a cloud of `id` keeps. One without `potion_contents` gives nothing and does not run.
pub(super) fn read(id: &str, nbt: &NbtCompound) -> Option<SavedCloud> {
    let name = id.strip_prefix("minecraft:").unwrap_or(id);
    let breath = match nbt.get(PARTICLE) {
        Some(Nbt::Compound(particle)) => match particle.get("type") {
            Some(Nbt::String(kind)) if kind == BREATH => true,
            _ => return None,
        },
        Some(_) => return None,
        None => false,
    };
    if name != "area_effect_cloud" {
        return None;
    }
    let contents = potion_contents(nbt.get(CONTENTS)?);
    let ticks = |key, default| u32::try_from(int(nbt, key, default)).unwrap_or_default();
    Some(SavedCloud {
        owner: owner(nbt),
        age: ticks("Age", 0),
        wait: ticks("WaitTime", WAIT),
        duration: int(nbt, "Duration", -1),
        again: ticks("ReapplicationDelay", WAIT),
        radius: float(nbt, "Radius", 3.0).clamp(0.0, WIDEST),
        radius_per_tick: float(nbt, "RadiusPerTick", 0.0),
        radius_on_use: float(nbt, "RadiusOnUse", 0.0),
        potion: contents.potion,
        effects: contents
            .custom_effects
            .iter()
            .map(SavedEffect::from)
            .collect(),
        color: contents.custom_color,
        scale: float(nbt, SCALE, 1.0).max(0.0),
        breath,
    })
}

/// Writes a cloud, if the entity is one, into its compound.
pub(super) fn write(cloud: Option<&SavedCloud>, out: &mut NbtCompound) {
    let Some(cloud) = cloud else {
        return;
    };
    let int = |v: u32| Nbt::Int(i32::try_from(v).unwrap_or(i32::MAX));
    out.insert("Age", int(cloud.age));
    out.insert("WaitTime", int(cloud.wait));
    out.insert("Duration", Nbt::Int(cloud.duration));
    out.insert("ReapplicationDelay", int(cloud.again));
    out.insert("Radius", Nbt::Float(cloud.radius));
    out.insert("RadiusPerTick", Nbt::Float(cloud.radius_per_tick));
    out.insert("RadiusOnUse", Nbt::Float(cloud.radius_on_use));
    out.insert(SCALE, Nbt::Float(cloud.scale));
    if cloud.breath {
        let mut particle = NbtCompound::new();
        particle.insert("type", Nbt::String(BREATH.into()));
        particle.insert("power", Nbt::Float(1.0));
        out.insert(PARTICLE, Nbt::Compound(particle));
    }
    if let Some(uuid) = cloud.owner {
        out.insert("Owner", uuid_ints(uuid));
    }
    let mut contents = NbtCompound::new();
    if let Some(potion) = &cloud.potion {
        contents.insert("potion", Nbt::String(potion.as_str().into()));
    }
    if let Some(color) = cloud.color {
        contents.insert("custom_color", Nbt::Int(color.cast_signed()));
    }
    let effects: Vec<EffectInstance> = cloud
        .effects
        .iter()
        .filter_map(EffectInstance::of_saved)
        .collect();
    let mut written = NbtCompound::new();
    write_effects(&mut written, &effects, 0.0);
    if let Some(list) = written.get("active_effects") {
        contents.insert("custom_effects", list.clone());
    }
    out.insert(CONTENTS, Nbt::Compound(contents));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cloud_of_breath_stays_one() {
        let breath = SavedCloud {
            breath: true,
            ..SavedCloud::default()
        };
        let mut nbt = NbtCompound::new();
        write(Some(&breath), &mut nbt);
        let read = read("minecraft:area_effect_cloud", &nbt);
        assert_eq!(read.map(|c| c.breath), Some(true));
    }
}
