//! Sleep and respawn points of players, and the dimension and day clock of worlds.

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
    forced: bool,
}

#[derive(ComponentType, Lift, Lower)]
#[component(record)]
struct ClockRow {
    rate: f32,
    paused: bool,
}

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

/// The sleep and respawn functions of `host:players/state` and `change`.
pub(super) fn players(import: Import<'_, '_>) -> Option<wasmtime::Result<()>> {
    Some(match import.function {
        "respawn-point" => import.answer(|call, (p,): (Id,)| {
            let (worlds, _) = call.at([p])?;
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
                            forced: point.forced,
                        }
                    })
                })
                .map_err(failed)
        }),
        "bed" => import.answer(|call, (p,): (Id,)| {
            let (worlds, _) = call.at([p])?;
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
        "set-respawn-point" => import.answer(
            |call, (p, w, x, y, z, yaw, forced): (Id, Id, i32, i32, i32, f32, bool)| {
                if !yaw.is_finite() {
                    return Err(failed("a yaw is a finite number"));
                }
                let pos = block(x, y, z)?;
                let (worlds, _) = call.at([p, w])?;
                let (dimension, _) = worlds
                    .row_of(handle(w))
                    .ok_or_else(|| failed("not a live world handle"))?;
                let point = RespawnPoint {
                    dimension,
                    pos,
                    yaw,
                    forced,
                };
                rest(call, p, RestChange::Point(Some(point)))
            },
        ),
        "clear-respawn-point" => {
            import.answer(|call, (p,): (Id,)| rest(call, p, RestChange::Point(None)))
        }
        _ => return None,
    })
}

/// The dimension and the clock of `host:worlds/read`.
pub(super) fn worlds(import: Import<'_, '_>) -> Option<wasmtime::Result<()>> {
    Some(match import.function {
        "dimension" => import.answer(|call, (w,): (Id,)| {
            let (worlds, _) = call.at([w])?;
            Ok(worlds.clock_of(handle(w)).map_err(failed)?.dimension)
        }),
        "clock" => import.answer(|call, (w,): (Id,)| {
            let (worlds, _) = call.at([w])?;
            let clock = worlds.clock_of(handle(w)).map_err(failed)?;
            Ok(ClockRow {
                rate: clock.rate,
                paused: clock.paused,
            })
        }),
        _ => return None,
    })
}
