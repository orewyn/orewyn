//! The body of a player.

use crate::kernel::{ClientOp, PostEffectChange};
use crate::model::{BodyChange, FishingLine};
use crate::plugin::contracts::ContractError;
use wasmtime::component::{ComponentType, Lift, Lower};

use super::attributes::ModifierRow;
use super::{Call, Id, Import, handle, rest};
use crate::plugin::host::host_api::failed;
use crate::plugin::host::host_players::vitals::{self, Vital};
use crate::plugin::host::host_players::{
    attribute, cooldown_group, damage, post_effect, set_attribute, set_cooldown, set_velocity,
    set_waypoint,
};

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

#[derive(ComponentType, Lift, Lower)]
#[component(record)]
struct WaypointRow {
    transmits: bool,
    color: Option<u32>,
    style: String,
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

/// The waypoint calls of `host:players`; other names go on to the rest.
fn waypoint(import: Import<'_, '_>) -> Option<wasmtime::Result<()>> {
    Some(match import.function {
        "waypoint" => import.answer(|call, (p,): (Id,)| {
            let (worlds, _) = call.by();
            worlds
                .with_client(handle(p), |row| WaypointRow {
                    transmits: row.waypoint.transmits,
                    color: row.waypoint.icon.color,
                    style: row.waypoint.icon.style.clone(),
                })
                .map_err(failed)
        }),
        "set-waypoint" => import.answer(|call, (p, color, style): (Id, Option<u32>, String)| {
            ask(call, p, set_waypoint(color, &style)?)
        }),
        _ => return post_effects(import),
    })
}

/// The post effect calls of `host:players`; other names go on to the rest.
fn post_effects(import: Import<'_, '_>) -> Option<wasmtime::Result<()>> {
    Some(match import.function {
        "post-effects" => import.answer(|call, (p,): (Id,)| {
            let (worlds, _) = call.by();
            worlds
                .with_client(handle(p), |row| row.post_effects.clone())
                .map_err(failed)
        }),
        "add-post-effect" => import.answer(|call, (p, effect): (Id, String)| {
            ask(call, p, post_effect(effect, PostEffectChange::Add)?)
        }),
        "remove-post-effect" => import.answer(|call, (p, effect): (Id, String)| {
            ask(call, p, post_effect(effect, PostEffectChange::Remove)?)
        }),
        "clear-post-effects" => import.answer(|call, (p,): (Id,)| {
            ask(call, p, ClientOp::PostEffects(PostEffectChange::Clear))
        }),
        _ => return rest::players(import),
    })
}

/// The attribute calls of `host:players/state` and `change`.
fn attributes(import: Import<'_, '_>) -> Option<wasmtime::Result<()>> {
    Some(match import.function {
        "attribute" => import.answer(|call, (p, name): (Id, String)| {
            let (worlds, _) = call.by();
            let a = attribute(&name)?;
            worlds
                .with_client(handle(p), |row| {
                    row.vitals.bases.get(a.name).copied().unwrap_or(a.base)
                })
                .map_err(failed)
        }),
        "attribute-value" => import.answer(|call, (p, name): (Id, String)| {
            let (worlds, _) = call.by();
            let a = attribute(&name)?;
            let uuid = worlds
                .with_client(handle(p), |row| row.uuid)
                .map_err(failed)?;
            let all = worlds.named_attributes(uuid).map_err(failed)?;
            all.value(a)
                .ok_or_else(|| failed(format!("the value of `{}` is not known", a.name)))
        }),
        "attribute-modifiers" => import.answer(|call, (p, name): (Id, String)| {
            let (worlds, _) = call.by();
            let a = attribute(&name)?;
            worlds
                .with_client(handle(p), |row| {
                    let all = row.vitals.modifiers.of(a.name).iter();
                    all.map(ModifierRow::from).collect::<Vec<_>>()
                })
                .map_err(failed)
        }),
        "add-attribute-modifier" => {
            import.answer(|call, (p, name, m): (Id, String, ModifierRow)| {
                change(call, p, m.added_to(&name)?)
            })
        }
        "set-attribute" => import.answer(|call, (p, name, value): (Id, String, f64)| {
            change(call, p, set_attribute(&name, value)?)
        }),
        _ => return waypoint(import),
    })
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
        "cooldown" => import.answer(|call, (p, group): (Id, String)| {
            let group = cooldown_group(&group)?;
            let (worlds, _) = call.by();
            worlds
                .with_client(handle(p), |row| {
                    let mut left = row.vitals.cooldowns.iter();
                    Ok(left
                        .find(|(g, _)| *g == group)
                        .map_or(0, |&(_, ticks)| ticks))
                })
                .map_err(failed)?
        }),
        "set-cooldown" => import.answer(|call, (p, group, ticks): (Id, String, u32)| {
            change(call, p, set_cooldown(&group, ticks)?)
        }),
        "set-velocity" => import.answer(|call, (p, x, y, z): (Id, f64, f64, f64)| {
            change(call, p, set_velocity([x, y, z])?)
        }),
        _ => return attributes(import),
    })
}
