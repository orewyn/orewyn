//! The `kinetic_weapon` component of the item reports.

use anyhow::Context;
use serde_json::Value;

use crate::model::item::{Kinetic, KineticCondition};

/// The component of an item, when it has one.
pub(super) fn of(components: &Value) -> anyhow::Result<Option<Kinetic>> {
    let Some(weapon) = components.get("minecraft:kinetic_weapon") else {
        return Ok(None);
    };
    let condition = |key: &str| weapon.get(key).map(condition).transpose();
    let number = |key: &str| weapon.get(key).and_then(Value::as_u64);
    Ok(Some(Kinetic {
        delay: u32::try_from(number("delay_ticks").unwrap_or(0))?,
        damage_multiplier: float(weapon, "damage_multiplier").unwrap_or(1.0),
        dismount: condition("dismount_conditions")?,
        knockback: condition("knockback_conditions")?,
        damage: condition("damage_conditions")?,
        sound: weapon
            .get("sound")
            .and_then(Value::as_str)
            .map(|s| s.trim_start_matches("minecraft:").to_owned()),
    }))
}

fn condition(at: &Value) -> anyhow::Result<KineticCondition> {
    let ticks = at.get("max_duration_ticks").and_then(Value::as_u64);
    Ok(KineticCondition {
        max_ticks: u32::try_from(ticks.context("a condition without its ticks")?)?,
        min_speed: float(at, "min_speed").unwrap_or(0.0),
        min_relative_speed: float(at, "min_relative_speed").unwrap_or(0.0),
    })
}

#[expect(clippy::cast_possible_truncation, reason = "a float in the data")]
fn float(at: &Value, key: &str) -> Option<f32> {
    at.get(key).and_then(Value::as_f64).map(|v| v as f32)
}
