//! Where the entities and the NPCs of a plugin are and go.

use crate::kernel::{Act, EntityChange, EntityView, Sender, Worlds};
use crate::plugin::contracts::{ContractError, Handle};
use orewyn_shared::world::db;
use orewyn_shared::world::mobs::{EntityMove, EntityPlace};
use wasmtime::component::{ComponentType, Lift, Lower};

use super::{Call, Id, Import, handle};
use crate::plugin::host::host_api::failed;
use crate::plugin::host::host_entities::{any, body, kind, living_kind, placed};
use crate::plugin::host::host_players;
use crate::plugin::host::host_npcs::{npc, pose};

#[derive(ComponentType, Lift, Lower)]
#[component(record)]
struct EntityRow {
    kind: String,
    x: f64,
    y: f64,
    z: f64,
    yaw: f32,
    pitch: f32,
}

fn row(view: &EntityView) -> EntityRow {
    let [x, y, z] = view.position;
    let [yaw, pitch] = view.rotation;
    EntityRow {
        kind: view.kind.clone(),
        x,
        y,
        z,
        yaw,
        pitch,
    }
}

/// A list of at most as many entries as the plugin may have entities.
fn list<T: db::Wire>(worlds: &Worlds, bytes: &[u8]) -> Result<Vec<T>, ContractError> {
    let list: Vec<T> = db::decode(bytes).ok_or_else(|| failed("the list cannot be read"))?;
    let most = worlds.max_entities();
    if list.len() > most {
        return Err(failed(format!("a list has at most {most} entries")));
    }
    Ok(list)
}

fn change(
    worlds: &Worlds,
    by: &Sender<'_>,
    world: Id,
    number: u32,
    change: EntityChange,
) -> Result<(), ContractError> {
    worlds
        .change_entity(by, handle(world), number, change)
        .map_err(failed)
}

fn teleport(position: [f64; 3], rotation: [f32; 2]) -> Result<EntityChange, ContractError> {
    let (position, rotation) = pose(position, rotation)?;
    Ok(EntityChange::Teleport { position, rotation })
}

fn teleport_many(call: &Call<'_>, world: Id, bytes: &[u8]) -> Result<(), ContractError> {
    let (worlds, by) = call.by();
    // Every move is checked before the first is asked for.
    let moves = list::<EntityMove>(worlds, bytes)?
        .into_iter()
        .map(|m| Ok((m.number, teleport(m.position, m.rotation)?)))
        .collect::<Result<Vec<_>, ContractError>>()?;
    moves
        .into_iter()
        .try_for_each(|(number, to)| change(worlds, &by, world, number, to))
}

/// What `read` makes of each entity of a list of numbers.
fn many<T>(
    call: &Call<'_>,
    world: Id,
    numbers: &[u8],
    read: impl FnMut(Option<&EntityView>) -> T,
) -> Result<Vec<T>, ContractError> {
    let (worlds, by) = call.by();
    let numbers = list::<u32>(worlds, numbers)?;
    worlds
        .read_entities_of(&by, handle(world), &numbers, read)
        .map_err(failed)
}

/// `host:entities/read` and `write`.
pub(super) fn entities(import: Import<'_, '_>) -> Option<wasmtime::Result<()>> {
    type Pose = (Id, u32, f64, f64, f64, f32, f32);
    type Spawn = (Id, u32, String, f64, f64, f64, f32, f32);
    type Around = (Id, f64, f64, f64, f64);
    type Turn = (Id, String, f32, f32);
    type SpawnMob = (Id, u32, String, f64, f64, f64, f32, f32, f32, String);
    Some(match import.function {
        "entity" => import.answer(|call, (w, number): (Id, u32)| {
            let (worlds, by) = call.by();
            worlds
                .read_entity(&by, handle(w), number, |v| v.map(row))
                .map_err(failed)
        }),
        "placed" => import.answer(|call, (w, x, y, z, radius): Around| {
            let (worlds, _) = call.by();
            placed::placed(worlds, handle(w), [x, y, z], radius)
        }),
        "turn-stand" => import.answer(|call, (w, uuid, yaw, pitch): Turn| {
            let (worlds, by) = call.by();
            placed::turn(worlds, &by, handle(w), &uuid, [yaw, pitch])
        }),
        "places" => import.answer(|call, (w, numbers): (Id, Vec<u8>)| {
            let places = many(call, w, &numbers, |v| {
                v.map(|v| EntityPlace {
                    kind: v.kind.clone(),
                    position: v.position,
                    rotation: v.rotation,
                })
            })?;
            Ok(db::encode(&places))
        }),
        "components" => import.answer(|call, (w, numbers, name): (Id, Vec<u8>, String)| {
            let data = many(call, w, &numbers, |v| {
                v.and_then(|v| v.components.get(&name))
                    .cloned()
                    .unwrap_or_default()
            })?;
            Ok(db::encode(&data))
        }),
        "spawn" => import.answer(|call, (w, number, name, x, y, z, yaw, pitch): Spawn| {
            let (worlds, by) = call.by();
            let (position, rotation) = pose([x, y, z], [yaw, pitch])?;
            let kind = kind(&name)?;
            let spawn = EntityChange::Spawn {
                kind,
                position,
                rotation,
                body: None,
            };
            change(worlds, &by, w, number, spawn)
        }),
        "spawn-mob" => import.answer(
            |call, (w, number, name, x, y, z, yaw, pitch, health, loot): SpawnMob| {
                let (worlds, by) = call.by();
                let (position, rotation) = pose([x, y, z], [yaw, pitch])?;
                let spawn = EntityChange::Spawn {
                    kind: living_kind(&name)?,
                    position,
                    rotation,
                    body: Some(body(health, loot)?),
                };
                change(worlds, &by, w, number, spawn)
            },
        ),
        "teleport" => import.answer(|call, (w, number, x, y, z, yaw, pitch): Pose| {
            let (worlds, by) = call.by();
            change(worlds, &by, w, number, teleport([x, y, z], [yaw, pitch])?)
        }),
        "teleport-many" => {
            import.answer(|call, (w, moves): (Id, Vec<u8>)| teleport_many(call, w, &moves))
        }
        _ => return None,
    })
}

/// `host:entities/any`.
pub(super) fn any(import: Import<'_, '_>) -> Option<wasmtime::Result<()>> {
    type Teleport = (String, Id, f64, f64, f64, f32, f32);
    Some(match import.function {
        "teleport" => import.answer(|call, (uuid, w, x, y, z, yaw, pitch): Teleport| {
            let (position, rotation) = pose([x, y, z], [yaw, pitch])?;
            let place = Act::Place {
                world: None,
                position: Some(position),
                rotation,
            };
            act(call, &uuid, Some(handle(w)), place)
        }),
        "turn" => import.answer(|call, (uuid, yaw, pitch): (String, f32, f32)| {
            let (_, rotation) = pose([0.0; 3], [yaw, pitch])?;
            let turn = Act::Place {
                world: None,
                position: None,
                rotation,
            };
            act(call, &uuid, None, turn)
        }),
        "damage" => import.answer(|call, (uuid, kind, amount): (String, String, f32)| {
            let hurt = Act::Body(host_players::damage(&kind, amount)?);
            act(call, &uuid, None, hurt)
        }),
        "push" => import.answer(|call, (uuid, x, y, z): (String, f64, f64, f64)| {
            let push = Act::Body(host_players::set_velocity([x, y, z])?);
            act(call, &uuid, None, push)
        }),
        "set-attribute" => {
            import.answer(|call, (uuid, name, value): (String, String, f64)| {
                let set = Act::Body(host_players::set_attribute(&name, value)?);
                act(call, &uuid, None, set)
            })
        }
        _ => return None,
    })
}

fn act(call: &Call<'_>, uuid: &str, to: Option<Handle>, act: Act) -> Result<(), ContractError> {
    let (worlds, by) = call.by();
    any::ask(worlds, &by, uuid, to, act)
}

/// `host:npcs/write`.
pub(super) fn npcs(import: Import<'_, '_>) -> Option<wasmtime::Result<()>> {
    type Spawn = (Id, u32, String, f64, f64, f64, f32, f32, bool, String, u8);
    Some(match import.function {
        "spawn" => import.answer(
            |call, (w, number, name, x, y, z, yaw, pitch, sneaking, skin, parts): Spawn| {
                let (worlds, by) = call.by();
                let npc = npc(&name, [x, y, z], [yaw, pitch], sneaking, &skin, parts)?;
                worlds
                    .spawn_npc(&by, handle(w), number, npc)
                    .map_err(failed)
            },
        ),
        "turn" => import.answer(
            |call, (w, number, viewer, yaw, pitch): (Id, u32, Id, f32, f32)| {
                let (worlds, by) = call.by();
                if !yaw.is_finite() || !pitch.is_finite() {
                    return Err(failed(format!("`{yaw} {pitch}` is not `yaw pitch`")));
                }
                worlds
                    .turn_npc(&by, handle(w), number, handle(viewer), [yaw, pitch])
                    .map_err(failed)
            },
        ),
        _ => return None,
    })
}
