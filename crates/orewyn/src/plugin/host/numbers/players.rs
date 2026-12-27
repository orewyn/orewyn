//! The body and the client of a player.

use crate::kernel::ClientOp;
use crate::model::{Abilities, BodyChange, FishingLine};
use crate::plugin::contracts::ContractError;
use wasmtime::component::{ComponentType, Lift, Lower};

use super::{Call, Id, Import, handle, rest};
use crate::plugin::host::host_api::failed;
use crate::plugin::host::host_players::vitals::{self, Vital};
use crate::plugin::host::host_players::{attribute, damage, set_attribute, set_velocity};

#[derive(ComponentType, Lift, Lower)]
#[component(record)]
struct VitalsRow {
    health: f32,
    #[component(name = "max-health")]
    max_health: f32,
    absorption: f32,
    food: u32,
    saturation: f32,
    level: u32,
    progress: f32,
    total: u32,
}

#[allow(clippy::struct_excessive_bools, reason = "the fields of a WIT record")]
#[derive(ComponentType, Lift, Lower)]
#[component(record)]
struct AbilitiesRow {
    invulnerable: bool,
    flying: bool,
    #[component(name = "may-fly")]
    may_fly: bool,
    instabuild: bool,
    #[component(name = "fly-speed")]
    fly_speed: f32,
    #[component(name = "walk-speed")]
    walk_speed: f32,
}

#[allow(clippy::struct_excessive_bools, reason = "the fields of a WIT record")]
#[derive(ComponentType, Lift, Lower)]
#[component(record)]
struct StanceRow {
    sneaking: bool,
    sprinting: bool,
    swimming: bool,
    gliding: bool,
    #[component(name = "using-item")]
    using_item: bool,
}

#[derive(ComponentType, Lift, Lower)]
#[component(record)]
struct BobberRow {
    x: f64,
    y: f64,
    z: f64,
    vx: f64,
    vy: f64,
    vz: f64,
    depth: f64,
    #[component(name = "on-ground")]
    on_ground: bool,
    lure: u32,
    luck: u32,
    biting: bool,
}

fn bobber(l: FishingLine) -> BobberRow {
    let [x, y, z] = l.position;
    let [vx, vy, vz] = l.velocity;
    BobberRow {
        x,
        y,
        z,
        vx,
        vy,
        vz,
        depth: l.depth,
        on_ground: l.on_ground,
        lure: l.lure.unsigned_abs(),
        luck: l.luck.unsigned_abs(),
        biting: l.biting,
    }
}

/// Asks for a change of a player's client.
pub(super) fn ask(call: &Call<'_>, player: Id, op: ClientOp) -> Result<(), ContractError> {
    let (worlds, by) = call.by();
    worlds.client_op(&by, handle(player), op).map_err(failed)
}

fn change(call: &Call<'_>, player: Id, change: BodyChange) -> Result<(), ContractError> {
    ask(call, player, ClientOp::Body(change))
}

fn vital(import: Import<'_, '_>, of: fn(f32) -> Vital) -> wasmtime::Result<()> {
    import.answer(move |call, (p, v): (Id, f32)| change(call, p, vitals::set(of(v))?))
}

fn count(import: Import<'_, '_>, of: fn(u32) -> Vital) -> wasmtime::Result<()> {
    import.answer(move |call, (p, v): (Id, u32)| change(call, p, vitals::set(of(v))?))
}

/// `host:players/state` and `change`.
pub(super) fn body(import: Import<'_, '_>) -> Option<wasmtime::Result<()>> {
    Some(match import.function {
        "online" => import.answer(|call, ()| {
            let (worlds, _) = call.by();
            let online = worlds.online().into_iter();
            Ok(online
                .flat_map(|h| [h.slot.to_le_bytes(), h.generation.to_le_bytes()])
                .flatten()
                .collect::<Vec<u8>>())
        }),
        "name" => import.answer(|call, (p,): (Id,)| {
            let (worlds, _) = call.by();
            worlds
                .with_client(handle(p), |row| row.name.clone())
                .map_err(failed)
        }),
        "vitals" => import.answer(|call, (p,): (Id,)| {
            let (worlds, _) = call.by();
            worlds
                .with_client(handle(p), |row| {
                    let v = &row.vitals;
                    VitalsRow {
                        health: v.health,
                        max_health: v.max_health,
                        absorption: v.absorption,
                        food: v.food,
                        saturation: v.saturation,
                        level: v.level,
                        progress: v.progress,
                        total: v.total,
                    }
                })
                .map_err(failed)
        }),
        "attribute" => import.answer(|call, (p, name): (Id, String)| {
            let (worlds, _) = call.by();
            let a = attribute(&name)?;
            worlds
                .with_client(handle(p), |row| {
                    row.vitals.bases.get(a.name).copied().unwrap_or(a.base)
                })
                .map_err(failed)
        }),
        "fishing" => import.answer(|call, (p,): (Id,)| {
            let (worlds, _) = call.by();
            worlds
                .with_client(handle(p), |row| row.line.map(bobber))
                .map_err(failed)
        }),
        "set-health" => vital(import, Vital::Health),
        "set-food" => count(import, Vital::Food),
        "set-saturation" => vital(import, Vital::Saturation),
        "set-level" => count(import, Vital::Level),
        "set-progress" => vital(import, Vital::Progress),
        "damage" => import.answer(|call, (p, kind, amount): (Id, String, f32)| {
            change(call, p, damage(&kind, amount)?)
        }),
        "set-attribute" => import.answer(|call, (p, name, value): (Id, String, f64)| {
            change(call, p, set_attribute(&name, value)?)
        }),
        "set-velocity" => import.answer(|call, (p, x, y, z): (Id, f64, f64, f64)| {
            change(call, p, set_velocity([x, y, z])?)
        }),
        _ => return rest::players(import),
    })
}

/// The numbers of `host:clients/read` and `manage`.
pub(super) fn client(import: Import<'_, '_>) -> Option<wasmtime::Result<()>> {
    Some(match import.function {
        "abilities" => import.answer(|call, (p,): (Id,)| {
            let (worlds, _) = call.by();
            worlds
                .with_client(handle(p), |row| {
                    let a = row.abilities;
                    AbilitiesRow {
                        invulnerable: a.invulnerable,
                        flying: a.flying,
                        may_fly: a.may_fly,
                        instabuild: a.instabuild,
                        fly_speed: a.fly_speed,
                        walk_speed: a.walk_speed,
                    }
                })
                .map_err(failed)
        }),
        "stance" => import.answer(|call, (p,): (Id,)| {
            let (worlds, _) = call.by();
            worlds
                .with_client(handle(p), |row| {
                    let s = row.stance;
                    StanceRow {
                        sneaking: s.sneaking,
                        sprinting: s.sprinting,
                        swimming: s.swimming,
                        gliding: s.gliding,
                        using_item: s.hand.is_some(),
                    }
                })
                .map_err(failed)
        }),
        "teleport" => import.answer(
            |call, (p, x, y, z, yaw, pitch): (Id, f64, f64, f64, f32, f32)| {
                let to = ClientOp::Teleport {
                    position: [x, y, z],
                    rotation: [yaw, pitch],
                };
                ask(call, p, to)
            },
        ),
        "set-abilities" => import.answer(
            |call,
             (p, invulnerable, flying, may_fly, instabuild, fly_speed, walk_speed): (
                Id,
                bool,
                bool,
                bool,
                bool,
                f32,
                f32,
            )| {
                if !fly_speed.is_finite() || !walk_speed.is_finite() {
                    return Err(failed("a speed is a finite number"));
                }
                let abilities = Abilities {
                    invulnerable,
                    flying,
                    may_fly,
                    instabuild,
                    fly_speed,
                    walk_speed,
                };
                ask(call, p, ClientOp::Abilities(abilities))
            },
        ),
        _ => return rest::players(import),
    })
}
