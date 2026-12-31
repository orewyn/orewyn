//! Sleep and respawn points of players, and the dimension, day clock and weather timers of
//! worlds.

use crate::kernel::{ClientOp, RestChange};
use crate::model::RespawnPoint;
use crate::plugin::contracts::ContractError;
use orewyn_shared::world::behaviour::Pos;
use wasmtime::component::{ComponentType, Lift, Lower};

use super::players::ask;
use super::{Call, Id, Import, handle};
use crate::plugin::host::host_api::failed;

/// How far from the middle of a world a respawn point may lie, across and up.
const MOST: (u32, u32) = (30_000_000, 4_096);

#[derive(ComponentType, Lift, Lower)]
#[component(record)]
struct RespawnRow {
    #[component(name = "world-id")]
    world_id: String,
    x: i32,
    y: i32,
    z: i32,
    yaw: f32,
    pitch: f32,
    forced: bool,
}

#[derive(ComponentType, Lift, Lower)]
#[component(record)]
struct ClockRow {
    rate: f32,
    paused: bool,
}

#[derive(ComponentType, Lift, Lower)]
#[component(record)]
struct WeatherRow {
    #[component(name = "clear-ticks")]
    clear_ticks: u32,
    #[component(name = "rain-ticks")]
    rain_ticks: u32,
    #[component(name = "thunder-ticks")]
    thunder_ticks: u32,
    raining: bool,
    thundering: bool,
}

/// A saved timer as a plugin reads it. A save may hold a time below 0, which counts as 0.
fn left(ticks: i32) -> u32 {
    u32::try_from(ticks).unwrap_or(0)
}

/// The arguments of `set-respawn-point`.
type SetPoint = (Id, Id, i32, i32, i32, f32, f32, bool);

fn rest(call: &Call<'_>, player: Id, change: RestChange) -> Result<(), ContractError> {
    ask(call, player, ClientOp::Rest(change))
}

fn block(x: i32, y: i32, z: i32) -> Result<Pos, ContractError> {
    let (across, up) = MOST;
    if x.unsigned_abs() > across || z.unsigned_abs() > across || y.unsigned_abs() > up {
        return Err(failed(format!("`{x} {y} {z}` is outside every world")));
    }
    Ok([x, y, z])
}

/// The build, sleep and respawn functions of `host:players/state` and `change`.
pub(super) fn players(import: Import<'_, '_>) -> Option<wasmtime::Result<()>> {
    Some(match import.function {
        "can-build" => import.answer(|call, (p, x, y, z): (Id, i32, i32, i32)| {
            let (worlds, _) = call.by();
            worlds.can_build(handle(p), [x, y, z]).map_err(failed)
        }),
        "respawn-point" => import.answer(|call, (p,): (Id,)| {
            let (worlds, _) = call.by();
            worlds
                .with_client(handle(p), |row| {
                    row.respawn.as_ref().map(|point| {
                        let [x, y, z] = point.pos;
                        RespawnRow {
                            world_id: point.dimension.clone(),
                            x,
                            y,
                            z,
                            yaw: point.yaw,
                            pitch: point.pitch,
                            forced: point.forced,
                        }
                    })
                })
                .map_err(failed)
        }),
        "shoulder" => import.answer(|call, (p, left): (Id, bool)| {
            let (worlds, _) = call.by();
            worlds
                .with_client(handle(p), |row| {
                    let [on_left, on_right] = &row.shoulders;
                    if left { on_left } else { on_right }.clone()
                })
                .map_err(failed)
        }),
        "bed" => import.answer(|call, (p,): (Id,)| {
            let (worlds, _) = call.by();
            worlds
                .with_client(handle(p), |row| {
                    row.stance.sleeping.map(|[x, y, z]| (x, y, z))
                })
                .map_err(failed)
        }),
        "sleep" => import.answer(|call, (p, x, y, z): (Id, i32, i32, i32)| {
            rest(call, p, RestChange::Sleep(block(x, y, z)?))
        }),
        "wake" => import.answer(|call, (p,): (Id,)| rest(call, p, RestChange::Wake)),
        "set-respawn-point" => {
            import.answer(|call, (p, w, x, y, z, yaw, pitch, forced): SetPoint| {
                if !yaw.is_finite() || !pitch.is_finite() {
                    return Err(failed("a yaw and a pitch are finite numbers"));
                }
                let pos = block(x, y, z)?;
                let (worlds, _) = call.by();
                let (dimension, _) = worlds
                    .row_of(handle(w))
                    .ok_or_else(|| failed("not a live world handle"))?;
                let point = RespawnPoint {
                    dimension,
                    pos,
                    yaw,
                    pitch,
                    forced,
                };
                rest(call, p, RestChange::Point(Some(point)))
            })
        }
        "clear-respawn-point" => {
            import.answer(|call, (p,): (Id,)| rest(call, p, RestChange::Point(None)))
        }
        _ => return None,
    })
}

/// The dimension, the clock and the weather timers of `host:worlds/read`.
pub(super) fn worlds(import: Import<'_, '_>) -> Option<wasmtime::Result<()>> {
    Some(match import.function {
        "weather-timers" => import.answer(|call, (w,): (Id,)| {
            let (worlds, _) = call.by();
            let weather = worlds.state_of(handle(w)).map_err(failed)?.weather;
            Ok(WeatherRow {
                clear_ticks: left(weather.clear_weather_time),
                rain_ticks: left(weather.rain_time),
                thunder_ticks: left(weather.thunder_time),
                raining: weather.raining,
                thundering: weather.thundering,
            })
        }),
        "dimension" => import.answer(|call, (w,): (Id,)| {
            let (worlds, _) = call.by();
            Ok(worlds.clock_of(handle(w)).map_err(failed)?.dimension)
        }),
        "clock" => import.answer(|call, (w,): (Id,)| {
            let (worlds, _) = call.by();
            let clock = worlds.clock_of(handle(w)).map_err(failed)?;
            Ok(ClockRow {
                rate: clock.rate,
                paused: clock.paused,
            })
        }),
        _ => return None,
    })
}
