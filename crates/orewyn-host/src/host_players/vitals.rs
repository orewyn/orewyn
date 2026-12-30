//! Setting health, food and experience, one value at a time.

use crate::model::BodyChange;
use crate::plugin::contracts::ContractError;

use super::failed;

/// One value of a body to set.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Vital {
    Health(f32),
    Food(u32),
    Saturation(f32),
    Level(u32),
    Progress(f32),
}

/// The change, when the value is one that a body can have.
pub(crate) fn set(vital: Vital) -> Result<BodyChange, ContractError> {
    let amount = |v: f32| v.is_finite() && v >= 0.0;
    let (fits, key, value) = match vital {
        Vital::Health(v) => (amount(v), "health", f64::from(v)),
        Vital::Food(v) => (v <= 20, "food", f64::from(v)),
        Vital::Saturation(v) => (amount(v), "saturation", f64::from(v)),
        Vital::Level(v) => (i32::try_from(v).is_ok(), "level", f64::from(v)),
        Vital::Progress(v) => ((0.0..1.0).contains(&v), "progress", f64::from(v)),
    };
    if !fits {
        return Err(failed(format!("`{key}={value}` cannot be set")));
    }
    let (mut health, mut food, mut saturation) = (None, None, None);
    let (mut level, mut progress) = (None, None);
    match vital {
        Vital::Health(v) => health = Some(v),
        Vital::Food(v) => food = Some(v),
        Vital::Saturation(v) => saturation = Some(v),
        Vital::Level(v) => level = Some(v),
        Vital::Progress(v) => progress = Some(v),
    }
    Ok(BodyChange::Vitals {
        health,
        food,
        saturation,
        level,
        progress,
    })
}
