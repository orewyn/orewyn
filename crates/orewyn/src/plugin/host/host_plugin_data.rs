//! The host contracts `host:data/read` and `write`
//! ([ADR-0424](../../../docs/adr/ADR-0424-data-that-plugins-store.md)).

use uuid::Uuid;

use crate::kernel::{DataOwner, Sender, Worlds};
use crate::plugin::contracts::{ContractError, Handle, Value};
use crate::plugin::host::host_api::{bad, failed};

fn uuid(id: &str) -> Result<Uuid, ContractError> {
    Uuid::parse_str(id).map_err(|_| failed(format!("`{id}` is no UUID")))
}

/// Answers one call of `host:data`.
pub(crate) fn call(
    worlds: &Worlds,
    by: &Sender<'_>,
    function: &str,
    args: &[Value],
) -> Result<Value, ContractError> {
    match (function, args) {
        ("player", [Value::Str(id)]) => {
            let data = worlds.player_plugin_data(uuid(id)?);
            return data.map(Value::Bytes).map_err(failed);
        }
        ("set-player", [Value::Str(id), Value::Str(key), Value::Bytes(entry)]) => {
            let set = worlds.set_player_plugin_data(by, uuid(id)?, key, entry);
            return set.map(|()| Value::Unit).map_err(failed);
        }
        _ => {}
    }
    let [Value::Handle(world), rest @ ..] = args else {
        return Err(bad(function));
    };
    let world = *world;
    if function.ends_with("entity") {
        return entity(worlds, by, world, function, rest);
    }
    let read = |owner| {
        worlds
            .plugin_data(world, owner)
            .map(Value::Bytes)
            .map_err(failed)
    };
    let write = |owner, key: &str, entry: &[u8]| {
        worlds
            .set_plugin_data(by, world, owner, key, entry)
            .map(|()| Value::Unit)
            .map_err(failed)
    };
    match (function, rest) {
        ("world", []) => worlds.world_data(world).map(Value::Bytes).map_err(failed),
        ("set-world", [Value::Str(key), Value::Bytes(entry)]) => worlds
            .set_world_data(by, world, key, entry)
            .map(|()| Value::Unit)
            .map_err(failed),
        ("chunk", [Value::S32(x), Value::S32(z)]) => read(DataOwner::chunk(*x, *z)),
        ("block", [Value::S32(x), Value::S32(y), Value::S32(z)]) => {
            read(DataOwner::block([*x, *y, *z]))
        }
        (
            "set-chunk",
            [
                Value::S32(x),
                Value::S32(z),
                Value::Str(key),
                Value::Bytes(entry),
            ],
        ) => write(DataOwner::chunk(*x, *z), key, entry),
        (
            "set-block",
            [
                Value::S32(x),
                Value::S32(y),
                Value::S32(z),
                Value::Str(key),
                Value::Bytes(entry),
            ],
        ) => write(DataOwner::block([*x, *y, *z]), key, entry),
        (f, _) => Err(bad(f)),
    }
}

/// The calls about entities.
fn entity(
    worlds: &Worlds,
    by: &Sender<'_>,
    world: Handle,
    function: &str,
    rest: &[Value],
) -> Result<Value, ContractError> {
    // An empty plugin ID is the calling one.
    let of = |plugin: &str, number: u32| {
        let plugin = if plugin.is_empty() { by.plugin } else { plugin };
        (plugin.to_owned(), number)
    };
    match (function, rest) {
        ("any-entity", [Value::Str(id)]) => worlds
            .named_entity_data(world, uuid(id)?)
            .map(Value::Bytes)
            .map_err(failed),
        ("set-any-entity", [Value::Str(id), Value::Str(key), Value::Bytes(entry)]) => worlds
            .set_named_entity_data(by, world, uuid(id)?, key, entry)
            .map(|()| Value::Unit)
            .map_err(failed),
        ("entity", [Value::Str(plugin), Value::U32(number)]) => worlds
            .entity_plugin_data(world, &of(plugin, *number))
            .map(Value::Bytes)
            .map_err(failed),
        (
            "set-entity",
            [
                Value::Str(plugin),
                Value::U32(number),
                Value::Str(key),
                Value::Bytes(entry),
            ],
        ) => worlds
            .set_entity_plugin_data(by, world, &of(plugin, *number), key, entry)
            .map(|()| Value::Unit)
            .map_err(failed),
        (f, _) => Err(bad(f)),
    }
}
