//! The host contracts `host:players`: messages, and a player's body
//! ([ADR i0441](../../../docs/adr/i0441-plugins-change-the-player-s-body.md)).

use crate::kernel::{ClientOp, Sender, Worlds};
use crate::model::{BodyChange, Effect, EffectInstance, MAX_VELOCITY, Settable, Text, Vitals};
use crate::plugin::contracts::{ContractError, Handle, Value};

mod vitals;

fn failed(e: impl Into<String>) -> ContractError {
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
    let change = match (contract, function, rest) {
        ("host:players/state", "vitals", []) => {
            return Ok(Value::Str(vitals::text(&row.vitals)));
        }
        ("host:players/state", "effects", []) => return Ok(Value::Str(effects(&row.vitals))),
        ("host:players/state", "attribute", [Value::Str(name)]) => {
            let a = attribute(name)?;
            let value = row.vitals.bases.get(a.name).copied().unwrap_or(a.base);
            return Ok(Value::Str(value.to_string()));
        }
        ("host:players/change", "set-vitals", [Value::Str(lines)]) => vitals::parse(lines)?,
        ("host:players/change", "damage", [Value::Str(kind), Value::Str(amount)]) => {
            damage(kind, amount)?
        }
        ("host:players/change", "give-experience", [Value::U32(points)]) => {
            BodyChange::Experience(*points)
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
        ("host:players/change", "set-attribute", [Value::Str(name), Value::Str(value)]) => {
            set_attribute(name, value)?
        }
        ("host:players/change", "reset-attribute", [Value::Str(name)]) => {
            BodyChange::Attribute(attribute(name)?.name, None)
        }
        ("host:players/change", "set-velocity", [Value::Str(velocity)]) => set_velocity(velocity)?,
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

fn effect(name: &str) -> Result<Effect, ContractError> {
    Effect::from_name(name).ok_or_else(|| failed(format!("no effect `{name}`")))
}

fn add_effect(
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

fn attribute(name: &str) -> Result<&'static Settable, ContractError> {
    Settable::named(name).ok_or_else(|| failed(format!("`{name}` is no attribute to set")))
}

fn set_attribute(name: &str, value: &str) -> Result<BodyChange, ContractError> {
    let a = attribute(name)?;
    let (least, most) = a.range;
    let value = value.parse::<f64>().ok();
    let value = value
        .filter(|v| (least..=most).contains(v))
        .ok_or_else(|| failed(format!("`{}` is from {least} to {most}", a.name)))?;
    Ok(BodyChange::Attribute(a.name, Some(value)))
}

fn damage(kind: &str, amount: &str) -> Result<BodyChange, ContractError> {
    let amount = amount.parse::<f32>().ok();
    let amount = amount
        .filter(|a| *a > 0.0 && *a <= 1024.0)
        .ok_or_else(|| failed("an amount is above 0 and at most 1024"))?;
    let kind = kind.strip_prefix("minecraft:").unwrap_or(kind);
    Ok(BodyChange::Damage(kind.to_owned(), amount))
}

fn set_velocity(text: &str) -> Result<BodyChange, ContractError> {
    let wrong = || {
        failed(format!(
            "`{text}` is not `x y z`, each from -{MAX_VELOCITY} to {MAX_VELOCITY}"
        ))
    };
    let parts: Vec<f64> = text
        .split_whitespace()
        .map(str::parse)
        .collect::<Result<_, _>>()
        .map_err(|_| wrong())?;
    let velocity: [f64; 3] = parts.try_into().map_err(|_| wrong())?;
    if velocity.iter().all(|v| v.abs() <= MAX_VELOCITY) {
        Ok(BodyChange::Velocity(velocity))
    } else {
        Err(wrong())
    }
}
