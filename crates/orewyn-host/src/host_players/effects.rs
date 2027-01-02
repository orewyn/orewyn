//! The status effects that a plugin names and gives.

use crate::model::{BodyChange, Effect, EffectInstance};
use crate::plugin::contracts::{ContractError, Value};
use crate::plugin::host::host_api::failed;
use crate::plugin::host::host_entities::any;

pub(crate) fn effect(name: &str) -> Result<Effect, ContractError> {
    Effect::from_name(name).ok_or_else(|| failed(format!("no effect `{name}`")))
}

pub(crate) fn add_effect(
    name: &str,
    amplifier: u32,
    duration: i32,
    particles: bool,
) -> Result<BodyChange, ContractError> {
    let effect = effect(name)?;
    let amplifier = u8::try_from(amplifier)
        .map_err(|_| failed(format!("an amplifier is at most 255, not {amplifier}")))?;
    if duration != -1 && duration < 1 {
        return Err(failed(format!(
            "a duration is at least 1 tick, or -1 for one that never ends, not {duration}"
        )));
    }
    let mut new = EffectInstance::new(effect, amplifier, duration);
    new.particles = particles;
    Ok(BodyChange::AddEffect(new, None))
}

/// The effect of `change` from the UUID in `source`, if it holds one.
pub(super) fn from(mut change: BodyChange, source: &[Value]) -> Result<BodyChange, ContractError> {
    if let (BodyChange::AddEffect(_, by), [Value::Str(uuid)]) = (&mut change, source) {
        *by = Some(any::uuid(uuid)?);
    }
    Ok(change)
}
