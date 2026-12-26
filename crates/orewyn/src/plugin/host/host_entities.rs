//! The host contracts `host:entities/read` and `write`: the entities that a
//! plugin spawns ([ADR i0194](../../../docs/adr/i0194-plugin-entities.md)).
//! What a plugin gives is checked here, before it reaches the kernel.

use crate::kernel::entities::living_size;
use crate::kernel::entity_tracking::EntityKind;
use crate::kernel::{EntityChange, EntityView, Hide, Sender, Worlds};
use crate::plugin::contracts::{ContractError, Handle, Value};
use orewyn_shared::world::db;

use crate::plugin::host::ctx::Caller;
use crate::plugin::host::host_api::{bad, failed};
use crate::plugin::host::host_hidden;
use crate::plugin::host::host_npcs::{Pose, pose};

pub(crate) mod describe;
mod drive;
mod mob;
mod restore;

/// The type of an entity that a plugin may spawn, without `minecraft:`.
fn kind(name: &str) -> Result<String, ContractError> {
    let name = name.strip_prefix("minecraft:").unwrap_or(name);
    if name == "player" || EntityKind::by_name(name).is_none() {
        return Err(failed(format!(
            "`{name}` is not an entity type that a plugin can spawn"
        )));
    }
    Ok(name.to_owned())
}

/// The type of a mob with a body: one that lives.
fn living_kind(name: &str) -> Result<String, ContractError> {
    let name = kind(name)?;
    if living_size(&name).is_none() {
        return Err(failed(format!("`{name}` is not a mob")));
    }
    Ok(name)
}

fn place(text: &str) -> Result<Pose, ContractError> {
    let at = pose(text)?;
    if at.2 {
        return Err(failed(format!("`{text}` is not `x y z yaw pitch`")));
    }
    Ok(at)
}

/// A component of the caller's manifest, and its row size.
fn own(caller: &Caller, component: &str) -> Result<usize, ContractError> {
    caller.components.get(component).copied().ok_or_else(|| {
        failed(format!(
            "`{component}` is not a component that this plugin defines"
        ))
    })
}

fn state(view: Option<&EntityView>) -> String {
    view.map_or_else(String::new, |v| {
        let [x, y, z] = v.position;
        let [yaw, pitch] = v.rotation;
        format!("{} {x} {y} {z} {yaw} {pitch}", v.kind)
    })
}

/// The change that one call of `host:entities/write` asks for.
fn change(
    caller: &Caller,
    function: &str,
    rest: &[Value],
) -> Result<(u32, EntityChange), ContractError> {
    Ok(match (function, rest) {
        ("spawn", [Value::U32(number), Value::Str(name), Value::Str(at)]) => {
            let (position, rotation, _) = place(at)?;
            let kind = kind(name)?;
            (
                *number,
                EntityChange::Spawn {
                    kind,
                    position,
                    rotation,
                    body: None,
                },
            )
        }
        (
            "spawn-mob",
            [
                Value::U32(number),
                Value::Str(name),
                Value::Str(at),
                Value::Str(body),
            ],
        ) => {
            let (position, rotation, _) = place(at)?;
            let kind = living_kind(name)?;
            let body = Some(mob::body(body)?);
            (
                *number,
                EntityChange::Spawn {
                    kind,
                    position,
                    rotation,
                    body,
                },
            )
        }
        ("teleport", [Value::U32(number), Value::Str(at)]) => {
            let (position, rotation, _) = place(at)?;
            (*number, EntityChange::Teleport { position, rotation })
        }
        ("remove", [Value::U32(number)]) => (*number, EntityChange::Remove),
        (
            "attach",
            [
                Value::U32(number),
                Value::Str(component),
                Value::Bytes(data),
            ],
        ) => {
            let size = own(caller, component)?;
            if data.len() != size {
                return Err(failed(format!(
                    "`{component}` has {size} bytes, not {}",
                    data.len()
                )));
            }
            let (component, data) = (component.clone(), data.clone());
            (*number, EntityChange::Attach { component, data })
        }
        ("detach", [Value::U32(number), Value::Str(component)]) => {
            own(caller, component)?;
            let component = component.clone();
            (*number, EntityChange::Detach { component })
        }
        (f, _) => return Err(bad(f)),
    })
}

/// Answers one call of `host:entities`; the world handle is the first
/// argument of every function.
pub(crate) fn call(
    worlds: &Worlds,
    caller: &Caller,
    function: &str,
    world: Handle,
    rest: &[Value],
) -> Result<Value, ContractError> {
    let by = Sender {
        plugin: &caller.plugin,
        world: caller.world.as_deref(),
        region: caller.region,
    };
    let subject = |number| Hide::Entity(world, number);
    if let Some(done) = host_hidden::numbered(worlds, &by, function, rest, subject) {
        return done;
    }
    match (function, rest) {
        ("drive", [Value::Bytes(data)]) => drive::drive(worlds, &by, world, data),
        (
            "restore",
            [
                Value::S32(x),
                Value::S32(y),
                Value::S32(z),
                Value::Bytes(data),
            ],
        ) => restore::restore(worlds, &by, world, [*x, *y, *z], data, None),
        (
            "restore-tagged",
            [
                Value::S32(x),
                Value::S32(y),
                Value::S32(z),
                Value::Bytes(data),
                Value::U32(tag),
            ],
        ) => restore::restore(worlds, &by, world, [*x, *y, *z], data, Some(*tag)),
        ("remove-restored", [Value::U32(tag)]) => worlds
            .remove_restored(&by, world, *tag)
            .map(|()| Value::Unit)
            .map_err(failed),
        ("entity", [Value::U32(number)]) => worlds
            .read_entity(&by, world, *number, state)
            .map(Value::Str)
            .map_err(failed),
        ("entities", []) => worlds
            .read_entities(&by, world)
            .map(|states| Value::Bytes(db::encode(&states)))
            .map_err(failed),
        ("component", [Value::U32(number), Value::Str(name)]) => worlds
            .read_entity(&by, world, *number, |v| {
                v.and_then(|v| v.components.get(name))
                    .cloned()
                    .unwrap_or_default()
            })
            .map(Value::Bytes)
            .map_err(failed),
        ("describe", [Value::U32(number), Value::Bytes(data)]) => {
            let kind = worlds.entity_kind(&by, world, *number).map_err(failed)?;
            let metadata = describe::metadata(worlds, &kind, data)?;
            worlds
                .change_entity(
                    &by,
                    world,
                    *number,
                    EntityChange::Describe { kind, metadata },
                )
                .map(|()| Value::Unit)
                .map_err(failed)
        }
        _ => {
            let (number, change) = change(caller, function, rest)?;
            worlds
                .change_entity(&by, world, number, change)
                .map(|()| Value::Unit)
                .map_err(failed)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_client_cannot_take_is_refused() {
        assert!(kind("minecraft:armor_stand").is_ok_and(|k| k == "armor_stand"));
        for wrong in ["player", "dragon_egg_cup", ""] {
            assert!(kind(wrong).is_err(), "{wrong:?}");
        }
        assert!(place("1 2 3 0 0").is_ok());
        assert!(place("1 2 3 0 0 sneaking").is_err());
    }
}
