//! The settings of worlds in `host:worlds`: the readers of `read` and the `set-*` functions of
//! `manage`
//! ([ADR-0367](../../../../../docs/adr/ADR-0367-plugins-set-the-settings-of-a-world.md)).

use crate::kernel::{Sender, Setting, WeatherKind, Worlds};
use crate::model::Difficulty;
use crate::plugin::contracts::{ContractError, Handle, Value};
use orewyn_shared::world::border::{MAX_CENTER, MAX_SIZE};
use orewyn_shared::world::game_rules::{GameRule, GameRules, RuleValue};
use orewyn_shared::world::weather::Weather;

use super::host_api::{bad, failed};
use super::host_worlds::done;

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
        (f, _) => return Err(bad(f)),
    })
}

/// The slowest and fastest clock that `/time rate` takes.
const CLOCK_RATES: std::ops::RangeInclusive<f32> = 0.00001..=1000.0;

pub(super) fn clock_rate(rate: f32) -> Result<Setting, ContractError> {
    if !CLOCK_RATES.contains(&rate) {
        let (least, most) = (CLOCK_RATES.start(), CLOCK_RATES.end());
        return Err(failed(format!("a clock rate is {least} to {most}")));
    }
    Ok(Setting::ClockRate(rate))
}

/// The timers that `set-weather-timers` asks for. A save holds them as `i32`, so a longer time
/// is cut to the longest.
pub(super) fn weather_timers(ticks: [u32; 3], raining: bool, thundering: bool) -> Weather {
    let [clear_weather_time, rain_time, thunder_time] =
        ticks.map(|t| i32::try_from(t).unwrap_or(i32::MAX));
    Weather {
        clear_weather_time,
        rain_time,
        thunder_time,
        raining,
        thundering,
    }
}

pub(super) fn border_center(x: f64, z: f64) -> Result<Setting, ContractError> {
    if !(x.abs() <= MAX_CENTER && z.abs() <= MAX_CENTER) {
        return Err(failed(format!(
            "a border centre is at most {MAX_CENTER} blocks out"
        )));
    }
    Ok(Setting::BorderCenter(x, z))
}

pub(super) fn border_size(size: f64, ticks: u64) -> Result<Setting, ContractError> {
    if !(1.0..=MAX_SIZE).contains(&size) {
        return Err(failed(format!("a border is 1 to {MAX_SIZE} blocks wide")));
    }
    // The longest change that the command takes.
    let longest = u64::from(i32::MAX.unsigned_abs());
    let ticks = i64::try_from(ticks.min(longest)).unwrap_or_default();
    Ok(Setting::BorderSize(size, ticks))
}

pub(super) fn border_harm(
    damage_per_block: f64,
    safe_zone: f64,
    blocks: u32,
    time: u32,
) -> Result<Setting, ContractError> {
    let fits = |v: f64| v.is_finite() && v >= 0.0;
    if !fits(damage_per_block) || !fits(safe_zone) {
        return Err(failed("border damage and safe zone are not negative"));
    }
    Ok(Setting::BorderHarm {
        damage_per_block,
        safe_zone,
        warning_blocks: i32::try_from(blocks).unwrap_or(i32::MAX),
        warning_time: i32::try_from(time).unwrap_or(i32::MAX),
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

/// Answers `weather`, `difficulty` and `rule`.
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
        (f, _) => return Err(bad(f)),
    };
    Ok(Value::Str(text))
}
