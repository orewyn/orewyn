//! Places of worlds: the spawn point, the border, and what happens at a point.

use crate::kernel::{CopyRequest, Deed, NewWorld, Setting};
use crate::plugin::contracts::ContractError;
use orewyn_shared::world::seed_from_text;
use wasmtime::component::{ComponentType, Lift, Lower};

use super::{Call, Id, Import, handle, rest};
use crate::plugin::host::host_api::failed;
use crate::plugin::host::host_world_settings::{
    border_center, border_harm, border_size, clock_rate, weather_timers,
};
use crate::plugin::host::host_worlds::{done_unit, given, point};

#[derive(ComponentType, Lift, Lower)]
#[component(record)]
struct BorderRow {
    #[component(name = "center-x")]
    center_x: f64,
    #[component(name = "center-z")]
    center_z: f64,
    size: f64,
    #[component(name = "target-size")]
    target_size: f64,
    #[component(name = "ticks-left")]
    ticks_left: i64,
    #[component(name = "damage-per-block")]
    damage_per_block: f64,
    #[component(name = "safe-zone")]
    safe_zone: f64,
    #[component(name = "warning-blocks")]
    warning_blocks: i32,
    #[component(name = "warning-ticks")]
    warning_ticks: i32,
}

type Spawn = Option<(f64, f64, f64)>;

fn spawn_point(spawn: Spawn) -> Result<Spawn, ContractError> {
    spawn.map(|(x, y, z)| point(x, y, z)).transpose()
}

fn set(call: &Call<'_>, world: Id, setting: Setting) -> Result<(), ContractError> {
    let (worlds, by) = call.by();
    done_unit(worlds.change_setting(&by, handle(world), setting))
}

fn cause(call: &Call<'_>, world: Id, deed: Deed) -> Result<(), ContractError> {
    let (worlds, by) = call.by();
    done_unit(worlds.cause(&by, handle(world), deed))
}

/// `host:worlds` and `host:saved-worlds/manage`.
pub(super) fn worlds(import: Import<'_, '_>) -> Option<wasmtime::Result<()>> {
    let saved = import.contract.starts_with("host:saved-worlds/");
    Some(match import.function {
        "spawn" => import.answer(|call, (w,): (Id,)| {
            let (worlds, _) = call.by();
            let (_, row) = worlds
                .row_of(handle(w))
                .ok_or_else(|| failed("not a live world handle"))?;
            Ok(row.spawn)
        }),
        "local-difficulty" => import.answer(|call, (w, x, z): (Id, i32, i32)| {
            let (worlds, _) = call.by();
            worlds.local_difficulty(handle(w), x, z).map_err(failed)
        }),
        "border" => import.answer(|call, (w,): (Id,)| {
            let (worlds, _) = call.by();
            let border = worlds.state_of(handle(w)).map_err(failed)?.border;
            let center = border.center();
            Ok(BorderRow {
                center_x: center.x,
                center_z: center.z,
                size: border.size(),
                target_size: border.lerp_target(),
                ticks_left: border.lerp_time(),
                damage_per_block: border.damage_per_block,
                safe_zone: border.safe_zone,
                warning_blocks: border.warning_blocks,
                warning_ticks: border.warning_time,
            })
        }),
        "set-clock-rate" => {
            import.answer(|call, (w, rate): (Id, f32)| set(call, w, clock_rate(rate)?))
        }
        "run-time" => import.answer(|call, (w,): (Id,)| set(call, w, Setting::RunDay)),
        "set-clock-paused" => import
            .answer(|call, (w, paused): (Id, bool)| set(call, w, Setting::ClockPaused(paused))),
        "set-weather-timers" => {
            import.answer(
                |call,
                 (w, clear, rain, thunder, raining, thundering): (
                    Id,
                    u32,
                    u32,
                    u32,
                    bool,
                    bool,
                )| {
                    let timers = weather_timers([clear, rain, thunder], raining, thundering);
                    set(call, w, Setting::WeatherTimers(timers))
                },
            )
        }
        "set-border-center" => {
            import.answer(|call, (w, x, z): (Id, f64, f64)| set(call, w, border_center(x, z)?))
        }
        "set-border-size" => import.answer(|call, (w, size, ticks): (Id, f64, u64)| {
            set(call, w, border_size(size, ticks)?)
        }),
        "set-border-harm" => import.answer(
            |call, (w, damage, safe, blocks, ticks): (Id, f64, f64, u32, u32)| {
                set(call, w, border_harm(damage, safe, blocks, ticks)?)
            },
        ),
        "set-spawn" => import.answer(
            |call, (w, x, y, z, yaw, pitch): (Id, f64, f64, f64, f32, f32)| {
                let spawn = point(x, y, z)?;
                if !(yaw.is_finite() && pitch.is_finite()) {
                    return Err(failed("a rotation is two numbers of degrees"));
                }
                set(call, w, Setting::Spawn(spawn, [yaw, pitch]))
            },
        ),
        f @ ("move-player-to" | "move-player-seamlessly") => {
            moving(import, f == "move-player-seamlessly")
        }
        _ => return creating(import, saved),
    })
}

/// `move-player-to`, and `move-player-seamlessly`.
fn moving(import: Import<'_, '_>, seamless: bool) -> wasmtime::Result<()> {
    import.answer(move |call, (p, w, x, y, z): (Id, Id, f64, f64, f64)| {
        let (worlds, by) = call.by();
        let at = point(x, y, z)?;
        let (p, w) = (handle(p), handle(w));
        if seamless {
            done_unit(worlds.move_player_seamlessly(&by, p, w, at))
        } else {
            done_unit(worlds.move_player(&by, p, w, Some(at)))
        }
    })
}

/// The `create` of `host:worlds` and of `host:saved-worlds/manage`.
fn creating(import: Import<'_, '_>, saved: bool) -> Option<wasmtime::Result<()>> {
    Some(match import.function {
        "create" if saved => import.answer(
            |call, (id, spawn, generator, seed): (String, Spawn, String, String)| {
                let (worlds, by) = call.by();
                let new = NewWorld {
                    id,
                    spawn: spawn_point(spawn)?,
                    generator: given(&generator),
                    seed: seed_from_text(&seed),
                };
                worlds.create_saved(&by, new).map(super::id).map_err(failed)
            },
        ),
        "create" => {
            import.answer(
                |call,
                 (id, spawn, template, generator, seed): (
                    String,
                    Spawn,
                    String,
                    String,
                    String,
                )| {
                    let (worlds, by) = call.by();
                    let from = CopyRequest {
                        template: given(&template),
                        generator: given(&generator),
                        seed: seed_from_text(&seed),
                    };
                    worlds
                        .create(&by, &id, spawn_point(spawn)?, from)
                        .map(super::id)
                        .map_err(failed)
                },
            )
        }
        _ => return rest::worlds(import),
    })
}

/// What `host:blocks/write` causes at a point.
pub(super) fn blocks(import: Import<'_, '_>) -> Option<wasmtime::Result<()>> {
    Some(match import.function {
        "explode" => import.answer(
            |call, (w, x, y, z, power, fire, breaks): (Id, f64, f64, f64, u32, bool, bool)| {
                let (x, y, z) = point(x, y, z)?;
                let at = [x, y, z];
                cause(
                    call,
                    w,
                    Deed::Explode {
                        at,
                        power,
                        fire,
                        breaks,
                    },
                )
            },
        ),
        "strike-lightning" => {
            import.answer(|call, (w, x, y, z, harmless): (Id, f64, f64, f64, bool)| {
                let (x, y, z) = point(x, y, z)?;
                let at = [x, y, z];
                cause(call, w, Deed::Lightning { at, harmless })
            })
        }
        _ => return None,
    })
}
