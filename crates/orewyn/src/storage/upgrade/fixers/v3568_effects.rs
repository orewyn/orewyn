//! 1.20.2: status effects are named, not numbered.

use crate::protocol::NbtCompound;

use crate::storage::upgrade::block_entities::util::{int_at, rename_key, str_at, text_tag};
use crate::storage::upgrade::fixer::{FixError, Fixer};
use crate::storage::upgrade::nbt::{child, each};

pub(crate) const FIXER: Fixer = Fixer {
    block_entity: Some(beacon),
    item: Some(item),
    ..Fixer::new(3568, "status effect ids")
};

/// Effect 1 is the first.
const EFFECTS: &str = "speed slowness haste mining_fatigue strength instant_health \
    instant_damage jump_boost nausea regeneration resistance fire_resistance water_breathing \
    invisibility blindness night_vision hunger weakness poison wither health_boost absorption \
    saturation glowing levitation luck unluck slow_falling conduit_power dolphins_grace bad_omen \
    hero_of_the_village darkness";

/// Moves the numbered effect at `from` to the named one at `to`. An unknown number is
/// dropped, as vanilla does.
fn name_effect(c: &mut NbtCompound, from: &str, to: &str) {
    let number = int_at(c, from);
    if c.remove(from).is_none() {
        return;
    }
    let number = number.and_then(|n| usize::try_from(n.checked_sub(1)?).ok());
    if let Some(name) = number.and_then(|n| EFFECTS.split_whitespace().nth(n)) {
        c.insert(to, text_tag(format!("minecraft:{name}")));
    }
}

fn instance(c: &mut NbtCompound) -> Result<(), FixError> {
    name_effect(c, "Id", "id");
    for (from, to) in [
        ("Ambient", "ambient"),
        ("Amplifier", "amplifier"),
        ("Duration", "duration"),
        ("ShowParticles", "show_particles"),
        ("ShowIcon", "show_icon"),
        ("HiddenEffect", "hidden_effect"),
    ] {
        rename_key(c, from, to);
    }
    child(c, "hidden_effect", instance)
}

fn instances(c: &mut NbtCompound, from: &str, to: &str) -> Result<(), FixError> {
    rename_key(c, from, to);
    each(c, to, instance)
}

#[expect(clippy::unnecessary_wraps, reason = "a `Fixer` hook")]
fn beacon(c: &mut NbtCompound) -> Result<(), FixError> {
    if str_at(c, "id") == Some("minecraft:beacon") {
        for (from, to) in [
            ("Primary", "primary_effect"),
            ("Secondary", "secondary_effect"),
        ] {
            name_effect(c, from, to);
        }
    }
    Ok(())
}

fn item(c: &mut NbtCompound) -> Result<(), FixError> {
    match str_at(c, "id") {
        Some("minecraft:suspicious_stew") => child(c, "tag", |tag| {
            rename_key(tag, "Effects", "effects");
            each(tag, "effects", |e| {
                name_effect(e, "EffectId", "id");
                rename_key(e, "EffectDuration", "duration");
                Ok(())
            })
        }),
        Some(
            "minecraft:potion"
            | "minecraft:splash_potion"
            | "minecraft:lingering_potion"
            | "minecraft:tipped_arrow",
        ) => child(c, "tag", |tag| {
            instances(tag, "CustomPotionEffects", "custom_potion_effects")
        }),
        _ => Ok(()),
    }
}

pub(crate) fn entity(c: &mut NbtCompound) -> Result<(), FixError> {
    instances(c, "ActiveEffects", "active_effects")
}
