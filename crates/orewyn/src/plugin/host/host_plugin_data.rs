//! The host contracts `host:data/read` and `write`
//! ([ADR i0800](../../../docs/adr/i0800-data-that-plugins-store.md)).

use crate::kernel::{DataOwner, Sender, Worlds};
use crate::plugin::contracts::{ContractError, Value};
use crate::plugin::host::host_api::{bad, failed};

/// Answers one call of `host:data`; the world handle is the first argument of every function.
pub(crate) fn call(
    worlds: &Worlds,
    by: &Sender<'_>,
    function: &str,
    args: &[Value],
) -> Result<Value, ContractError> {
    let [Value::Handle(world), rest @ ..] = args else {
        return Err(bad(function));
    };
    let world = *world;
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
