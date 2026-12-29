//! The attributes that effects change and that a client has to learn: it moves, fills
//! its attack indicator and draws its hearts by them.

use std::collections::BTreeMap;

use crate::kernel::combat::Living;
use crate::model::{AttributeKind, AttributeModifier, AttributeState};
use crate::model::{Effect, EffectInstance, Effects, Operation};

/// The effects that change an attribute: the attribute, the amount per level and whether
/// it multiplies.
const BY_EFFECT: [(Effect, &str, f64, bool); 12] = [
    (Effect::Speed, "movement_speed", 0.2_f32 as f64, true),
    (Effect::Slowness, "movement_speed", -0.15_f32 as f64, true),
    (Effect::Haste, "attack_speed", 0.1_f32 as f64, true),
    (Effect::MiningFatigue, "attack_speed", -0.1_f32 as f64, true),
    (Effect::Strength, "attack_damage", 3.0, false),
    (Effect::Weakness, "attack_damage", -4.0, false),
    (Effect::JumpBoost, "safe_fall_distance", 1.0, false),
    (Effect::HealthBoost, "max_health", 4.0, false),
    (Effect::Absorption, "max_absorption", 4.0, false),
    (Effect::Luck, "luck", 1.0, false),
    (Effect::Unluck, "luck", -1.0, false),
    (Effect::Invisibility, "waypoint_transmit_range", -1.0, true),
];

type Known = BTreeMap<Effect, EffectInstance>;

/// The attributes that clients are told of whose modifiers differ between two sets of
/// effects.
pub(super) fn changed(before: &Known, after: &Known) -> Vec<&'static str> {
    let level = |of: &Known, e| of.get(&e).map(|i| i.amplifier);
    let differ = BY_EFFECT
        .iter()
        .filter(|row| level(before, row.0) != level(after, row.0));
    let mut all: Vec<&str> = differ.filter_map(|row| told(row.1)).collect();
    all.dedup();
    all
}

/// The name of an attribute that effects change and clients are told of.
pub(super) fn told(attribute: &str) -> Option<&'static str> {
    let changed = BY_EFFECT.iter().any(|row| row.1 == attribute);
    let kind = AttributeKind::named(attribute).filter(|a| changed && a.synced);
    kind.map(|a| a.name)
}

/// What effects and sprinting put on the attributes of one player or mob.
pub(crate) fn modifiers(
    effects: &Effects,
    sprinting: bool,
) -> Vec<(&'static str, AttributeModifier)> {
    let mut all: Vec<(&str, AttributeModifier)> = BY_EFFECT
        .iter()
        .filter(|row| effects.get(row.0).is_some())
        .map(|&(effect, attribute, amount, multiplies)| {
            let modifier = AttributeModifier {
                id: format!("effect.{}", effect.name()),
                amount: amount * f64::from(effects.level(effect)),
                operation: if multiplies {
                    Operation::AddMultipliedTotal
                } else {
                    Operation::AddValue
                },
            };
            (attribute, modifier)
        })
        .collect();
    if sprinting {
        let modifier = AttributeModifier {
            id: "sprinting".to_owned(),
            amount: f64::from(0.3_f32),
            operation: Operation::AddMultipliedTotal,
        };
        all.push(("movement_speed", modifier));
    }
    all
}

/// What the client is told about `attributes`.
pub(super) fn states(living: &Living, attributes: &[&str], sprinting: bool) -> Vec<AttributeState> {
    // An update replaces all modifiers, also the one of sprinting that the client added.
    let all = modifiers(&living.effects, sprinting);
    attributes
        .iter()
        .filter_map(|&name| AttributeKind::named(name))
        .map(|a| AttributeState {
            attribute: a.name.to_owned(),
            base: a.base,
            modifiers: all
                .iter()
                .filter(|m| m.0 == a.name)
                .map(|m| m.1.clone())
                .collect(),
        })
        .collect()
}
