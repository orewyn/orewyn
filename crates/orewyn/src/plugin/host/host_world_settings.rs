//! The settings of worlds in `host:worlds`: the readers of `read` and the `set-*` functions of
//! `manage`
//! ([ADR i0520](../../../../../docs/adr/i0520-plugins-set-the-settings-of-a-world.md)).

use crate::kernel::{Sender, Setting, WeatherKind, WorldState, Worlds};
use crate::model::Difficulty;
use crate::plugin::contracts::{ContractError, Handle, Value};
use orewyn_shared::world::border::{MAX_CENTER, MAX_SIZE};
use orewyn_shared::world::game_rules::{GameRule, GameRules, RuleValue};

use super::host_api::{bad, failed};
use super::host_worlds::{done, parse_spawn};

/// Finite numbers, exactly `N` of them, separated by spaces.
fn numbers<const N: usize>(text: &str, what: &str) -> Result<[f64; N], ContractError> {
    let found: Option<Vec<f64>> = text
        .split_whitespace()
        .map(|p| p.parse::<f64>().ok().filter(|v| v.is_finite()))
        .collect();
    found
        .and_then(|n| <[f64; N]>::try_from(n).ok())
        .ok_or_else(|| failed(format!("`{text}` is not {what}")))
}

fn rule_named(name: &str) -> Result<GameRule, ContractError> {
    GameRule::from_id(name).ok_or_else(|| failed(format!("unknown game rule `{name}`")))
}

/// The setting that a `set-*` function asks for, checked as the command checks it.
fn setting(function: &str, args: &[Value]) -> Result<Setting, ContractError> {
    Ok(match (function, args) {
        ("set-time", [Value::U64(day)]) => Setting::Time(*day),
        ("set-weather", [Value::Str(kind), Value::U32(ticks)]) => {
            let kind = match kind.as_str() {
                "clear" => WeatherKind::Clear,
                "rain" => WeatherKind::Rain,
                "thunder" => WeatherKind::Thunder,
                _ => return Err(failed(format!("unknown weather `{kind}`"))),
            };
            let ticks = (*ticks > 0).then(|| i32::try_from(*ticks).unwrap_or(i32::MAX));
            Setting::Weather(kind, ticks)
        }
        ("set-difficulty", [Value::Str(name)]) => Setting::Difficulty(
            Difficulty::parse(name)
                .ok_or_else(|| failed(format!("unknown difficulty `{name}`")))?,
        ),
        ("set-rule", [Value::Str(name), Value::Str(word)]) => {
            let rule = rule_named(name)?;
            let value = RuleValue::parse(rule, word).map_err(failed)?;
            GameRules::default()
                .set(rule, value)
                .map_err(|e| failed(e.to_string()))?;
            Setting::Rule(rule, value)
        }
        ("set-border-center", [Value::Str(center)]) => {
            let [x, z] = numbers(center, "a centre `x z`")?;
            if x.abs() > MAX_CENTER || z.abs() > MAX_CENTER {
                return Err(failed(format!(
                    "a border centre is at most {MAX_CENTER} blocks out"
                )));
            }
            Setting::BorderCenter(x, z)
        }
        ("set-border-size", [Value::Str(size), Value::U64(ticks)]) => {
            let [size] = numbers(size, "a width")?;
            if !(1.0..=MAX_SIZE).contains(&size) {
                return Err(failed(format!("a border is 1 to {MAX_SIZE} blocks wide")));
            }
            // The longest change that the command takes.
            let longest = u64::from(i32::MAX.unsigned_abs());
            let ticks = i64::try_from((*ticks).min(longest)).unwrap_or_default();
            Setting::BorderSize(size, ticks)
        }
        ("set-border-harm", [Value::Str(harm), Value::U32(blocks), Value::U32(time)]) => {
            let [damage_per_block, safe_zone] = numbers(harm, "`damage-per-block safe-zone`")?;
            if damage_per_block < 0.0 || safe_zone < 0.0 {
                return Err(failed("border damage and safe zone are not negative"));
            }
            Setting::BorderHarm {
                damage_per_block,
                safe_zone,
                warning_blocks: i32::try_from(*blocks).unwrap_or(i32::MAX),
                warning_time: i32::try_from(*time).unwrap_or(i32::MAX),
            }
        }
        ("set-spawn", [Value::Str(position)]) => {
            let (x, y, z) =
                parse_spawn(position)?.ok_or_else(|| failed("a position is `x y z`"))?;
            Setting::Spawn(x, y, z)
        }
        (f, _) => return Err(bad(f)),
    })
}

/// Answers one `set-*` function.
pub(super) fn set(
    worlds: &Worlds,
    by: &Sender<'_>,
    function: &str,
    world: Handle,
    args: &[Value],
) -> Result<Value, ContractError> {
    done(worlds.change_setting(by, world, setting(function, args)?))
}

fn border(state: &WorldState) -> String {
    let border = state.border;
    let (x, z) = border.center();
    format!(
        "{x} {z} {} {} {} {} {} {} {}",
        border.size(),
        border.lerp_target(),
        border.lerp_time(),
        border.damage_per_block,
        border.safe_zone,
        border.warning_blocks,
        border.warning_time,
    )
}

/// Answers `weather`, `difficulty`, `rule` and `border`.
pub(super) fn get(
    worlds: &Worlds,
    function: &str,
    world: Handle,
    args: &[Value],
) -> Result<Value, ContractError> {
    let state = worlds.state_of(world).map_err(failed)?;
    let text = match (function, args) {
        ("weather", []) => match (state.weather.raining, state.weather.thundering) {
            (true, true) => "thunder".to_owned(),
            (true, false) => "rain".to_owned(),
            _ => "clear".to_owned(),
        },
        ("difficulty", []) => state.difficulty.name().to_owned(),
        ("rule", [Value::Str(name)]) => match state.rules.value(rule_named(name)?) {
            RuleValue::Bool(b) => b.to_string(),
            RuleValue::Int(i) => i.to_string(),
        },
        ("border", []) => border(&state),
        (f, _) => return Err(bad(f)),
    };
    Ok(Value::Str(text))
}
