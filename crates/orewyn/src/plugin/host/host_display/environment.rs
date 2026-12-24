//! The calls of `host:display` that give one player their own time, weather and border.

use crate::kernel::{ClientOp, Sender, Worlds};
use crate::model::{EnvironmentChange, PlayerBorder, PlayerCommand, PlayerTime, Weather};
use crate::plugin::contracts::{ContractError, Handle, Value};
use orewyn_shared::world::border::{MAX_CENTER, MAX_SIZE};

use super::failed;

fn weather(name: &str) -> Result<Weather, ContractError> {
    match name {
        "clear" => Ok(Weather::Clear),
        "rain" => Ok(Weather::Rain),
        "thunder" => Ok(Weather::Thunder),
        _ => Err(failed(format!("no weather `{name}`"))),
    }
}

fn border(square: &str, warning: u32) -> Result<PlayerBorder, ContractError> {
    let numbers: Vec<f64> = square
        .split_whitespace()
        .filter_map(|n| n.parse().ok())
        .collect();
    let [x, z, size] = numbers[..] else {
        return Err(failed(format!("a border is `x z size`, not `{square}`")));
    };
    // NaN and the infinities are in neither range.
    let center = -MAX_CENTER..=MAX_CENTER;
    if !center.contains(&x) || !center.contains(&z) || !(1.0..=MAX_SIZE).contains(&size) {
        return Err(failed(format!(
            "a border has a centre within {MAX_CENTER} of zero and a width of 1 to {MAX_SIZE}"
        )));
    }
    Ok(PlayerBorder {
        center: (x, z),
        size,
        warning_blocks: i32::try_from(warning).unwrap_or(i32::MAX),
    })
}

/// The change that a call asks for; `None` for a function of another kind.
fn change(function: &str, rest: &[Value]) -> Option<Result<EnvironmentChange, ContractError>> {
    use EnvironmentChange::{Border, Time};
    Some(match (function, rest) {
        ("player-time", [Value::U64(day), Value::Bool(moves)]) => Ok(Time(Some(PlayerTime {
            day: *day,
            moves: *moves,
        }))),
        ("reset-player-time", []) => Ok(Time(None)),
        ("player-weather", [Value::Str(name)]) => {
            weather(name).map(|w| EnvironmentChange::Weather(Some(w)))
        }
        ("reset-player-weather", []) => Ok(EnvironmentChange::Weather(None)),
        ("player-border", [Value::Str(square), Value::U32(warning)]) => {
            border(square, *warning).map(|b| Border(Some(b)))
        }
        ("reset-player-border", []) => Ok(Border(None)),
        _ => return None,
    })
}

/// Answers a call of this module; `None` for another one.
pub(super) fn call(
    worlds: &Worlds,
    by: &Sender<'_>,
    function: &str,
    player: Handle,
    rest: &[Value],
) -> Option<Result<(), ContractError>> {
    Some(change(function, rest)?.and_then(|change| {
        let command = PlayerCommand::Environment(change);
        worlds
            .client_op(by, player, ClientOp::Show(command))
            .map_err(failed)
    }))
}
