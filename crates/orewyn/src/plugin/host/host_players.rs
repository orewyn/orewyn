//! The host contracts `host:players`: messages, and a player's body
//! ([ADR-0340](../../../docs/adr/ADR-0340-plugins-change-the-player-s-body.md)).

use crate::kernel::{ClientOp, Sender, Worlds};
use crate::model::{BodyChange, Effect, EffectInstance, MAX_VELOCITY, Settable, Text, Vitals};
use crate::plugin::contracts::{ContractError, Handle, Value};

mod fishing;
pub(super) mod vitals;

pub(super) fn failed(e: impl Into<String>) -> ContractError {
    ContractError::Failed(e.into())
}

/// Answers one call; the player handle is the first argument of every function.
pub(crate) fn call(
    worlds: &Worlds,
    by: &Sender<'_>,
    contract: &str,
    function: &str,
    player: Handle,
    rest: &[Value],
) -> Result<Value, ContractError> {
    if let ("host:players/message", "send", [Value::Str(text)]) = (contract, function, rest) {
        return worlds
            .message(by, player, Text::plain(text.clone()))
            .map(|()| Value::Unit)
            .map_err(failed);
    }
    let row = worlds.client(player).map_err(failed)?;
    if let Some(answer) = fishing::call(worlds, by, contract, (function, player, rest)) {
        return answer;
    }
    let change = match (contract, function, rest) {
        ("host:players/state", "effects", []) => return Ok(Value::Str(effects(&row.vitals))),
        ("host:players/change", "give-experience", [Value::U32(points)]) => {
            BodyChange::Experience {
                amount: i64::from(*points),
                levels: false,
            }
        }
        ("host:players/change", "add-experience", [Value::S32(amount), Value::Bool(levels)]) => {
            BodyChange::Experience {
                amount: i64::from(*amount),
                levels: *levels,
            }
        }
        (
            "host:players/change",
            "add-effect",
            [
                Value::Str(name),
                Value::U32(amplifier),
                Value::S32(duration),
                Value::Bool(particles),
            ],
        ) => add_effect(name, *amplifier, *duration, *particles)?,
        ("host:players/change", "remove-effect", [Value::Str(name)]) => {
            BodyChange::RemoveEffect(effect(name)?)
        }
        ("host:players/change", "clear-effects", []) => BodyChange::ClearEffects,
        ("host:players/change", "reset-attribute", [Value::Str(name)]) => {
            BodyChange::Attribute(attribute(name)?.name, None)
        }
        (_, f, _) => {
            return Err(ContractError::BadCall(format!(
                "{f}: the arguments do not match the contract"
            )));
        }
    };
    worlds
        .client_op(by, player, ClientOp::Body(change))
        .map(|()| Value::Unit)
        .map_err(failed)
}

fn effects(vitals: &Vitals) -> String {
    let lines = vitals.effects.iter();
    let lines =
        lines.map(|(e, amplifier, duration)| format!("{} {amplifier} {duration}", e.name()));
    lines.collect::<Vec<_>>().join("\n")
}

pub(super) fn effect(name: &str) -> Result<Effect, ContractError> {
    Effect::from_name(name).ok_or_else(|| failed(format!("no effect `{name}`")))
}

pub(super) fn add_effect(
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
    Ok(BodyChange::AddEffect(new))
}

pub(super) fn attribute(name: &str) -> Result<&'static Settable, ContractError> {
    Settable::named(name).ok_or_else(|| failed(format!("`{name}` is no attribute to set")))
}

pub(super) fn set_attribute(name: &str, value: f64) -> Result<BodyChange, ContractError> {
    let a = attribute(name)?;
    let (least, most) = a.range;
    if !(least..=most).contains(&value) {
        return Err(failed(format!("`{}` is from {least} to {most}", a.name)));
    }
    Ok(BodyChange::Attribute(a.name, Some(value)))
}

pub(super) fn damage(kind: &str, amount: f32) -> Result<BodyChange, ContractError> {
    let (kind, amount) = hurt(kind, amount)?;
    Ok(BodyChange::Damage(kind, amount))
}

/// The name of a damage type without its namespace, and an amount in range.
pub(super) fn hurt(kind: &str, amount: f32) -> Result<(String, f32), ContractError> {
    if !(amount > 0.0 && amount <= 1024.0) {
        return Err(failed("an amount is above 0 and at most 1024"));
    }
    let kind = kind.strip_prefix("minecraft:").unwrap_or(kind);
    Ok((kind.to_owned(), amount))
}

pub(super) fn set_velocity(of: [f64; 3]) -> Result<BodyChange, ContractError> {
    velocity(of).map(BodyChange::Velocity)
}

/// A velocity in blocks per tick that the game takes.
pub(super) fn velocity(velocity: [f64; 3]) -> Result<[f64; 3], ContractError> {
    if velocity.iter().all(|v| v.abs() <= MAX_VELOCITY) {
        return Ok(velocity);
    }
    let [x, y, z] = velocity;
    Err(failed(format!(
        "`{x} {y} {z}` is not `x y z`, each from -{MAX_VELOCITY} to {MAX_VELOCITY}"
    )))
}
