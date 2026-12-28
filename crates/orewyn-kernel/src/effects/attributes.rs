//! The attributes that effects change and that a client has to learn: it moves, fills
//! its attack indicator and draws its hearts by them.

use std::collections::BTreeMap;

use crate::kernel::combat::Living;
use crate::model::{AttributeModifier, AttributeState, Effect, EffectInstance, Operation};

/// An attribute, its base for a player and what changes it: the effect, the amount per
/// level and whether it multiplies.
type Row = (&'static str, f64, &'static [(Effect, f64, bool)]);

const ROWS: [Row; 4] = [
    (
        "movement_speed",
        0.1_f32 as f64,
        &[
            (Effect::Speed, 0.2_f32 as f64, true),
            (Effect::Slowness, -0.15_f32 as f64, true),
        ],
    ),
    (
        "attack_speed",
        4.0,
        &[
            (Effect::Haste, 0.1_f32 as f64, true),
            (Effect::MiningFatigue, -0.1_f32 as f64, true),
        ],
    ),
    ("max_health", 20.0, &[(Effect::HealthBoost, 4.0, false)]),
    ("max_absorption", 0.0, &[(Effect::Absorption, 4.0, false)]),
];

type Known = BTreeMap<Effect, EffectInstance>;

/// The attributes whose modifiers differ between two sets of effects.
pub(super) fn changed(before: &Known, after: &Known) -> Vec<&'static Row> {
    let level = |of: &Known, e| of.get(&e).map(|i| i.amplifier);
    ROWS.iter()
        .filter(|(_, _, by)| {
            by.iter()
                .any(|&(e, _, _)| level(before, e) != level(after, e))
        })
        .collect()
}

/// The row of an attribute, if effects change it.
pub(super) fn row(attribute: &str) -> Option<&'static Row> {
    ROWS.iter().find(|r| r.0 == attribute)
}

/// What the client is told about the attributes of `rows`.
pub(super) fn states(living: &Living, rows: &[&Row], sprinting: bool) -> Vec<AttributeState> {
    rows.iter()
        .map(|&&(attribute, base, by)| {
            let mut modifiers: Vec<AttributeModifier> = by
                .iter()
                .filter(|(e, _, _)| living.has(*e))
                .map(|&(e, amount, multiplies)| AttributeModifier {
                    id: format!("effect.{}", e.name()),
                    amount: amount * f64::from(living.effects.level(e)),
                    operation: if multiplies {
                        Operation::AddMultipliedTotal
                    } else {
                        Operation::AddValue
                    },
                })
                .collect();
            // An update replaces all modifiers, also the one the client added itself.
            if sprinting && attribute == "movement_speed" {
                modifiers.push(AttributeModifier {
                    id: "sprinting".to_owned(),
                    amount: f64::from(0.3_f32),
                    operation: Operation::AddMultipliedTotal,
                });
            }
            AttributeState {
                attribute: attribute.to_owned(),
                base,
                modifiers,
            }
        })
        .collect()
}
