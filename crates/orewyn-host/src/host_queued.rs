//! The host contract whose calls queue something for a later tick, `host:schedule/timers`,
//! and those that ask about a world: paths, sensors and rays.

use crate::kernel::{Sender, Worlds};
use crate::plugin::contracts::{ContractError, Value};
use crate::plugin::host::host_worlds::done;

use crate::plugin::host::host_api::{bad, failed};

/// Answers `host:schedule/timers`.
pub(crate) fn timers(
    worlds: &Worlds,
    by: &Sender<'_>,
    function: &str,
    args: &[Value],
) -> Result<Value, ContractError> {
    match (function, args) {
        ("after" | "every", [Value::Str(name), Value::U32(ticks)]) => {
            done(worlds.schedule(by, name, *ticks, function == "every"))
        }
        ("after-applied", [Value::Str(name)]) => done(worlds.after_applied(by.plugin, name)),
        ("cancel", [Value::Str(name)]) => {
            worlds.unschedule(by, name).map(Value::Bool).map_err(failed)
        }
        (f, _) => Err(bad(f)),
    }
}

/// Answers `host:rays/query`.
fn rays(
    worlds: &Worlds,
    by: &Sender<'_>,
    function: &str,
    args: &[Value],
) -> Result<Value, ContractError> {
    let ("trace", [Value::Handle(world), Value::Bytes(rays)]) = (function, args) else {
        return Err(bad(function));
    };
    let (world, _) = worlds
        .row_of(*world)
        .ok_or_else(|| failed("not a live world handle"))?;
    let hits = worlds.trace(by.plugin, &world, rays).map_err(failed)?;
    Ok(Value::Bytes(hits))
}

/// Answers `host:sensors/query`.
fn sensors(
    worlds: &Worlds,
    by: &Sender<'_>,
    function: &str,
    args: &[Value],
) -> Result<Value, ContractError> {
    let ("sense", [Value::Handle(world), Value::Bytes(queries)]) = (function, args) else {
        return Err(bad(function));
    };
    let ticket = worlds.ask_senses(by, *world, queries).map_err(failed)?;
    Ok(Value::U64(ticket))
}

/// Answers `host:vibrations/listen` and `host:vibrations/emit`.
fn vibrations(
    worlds: &Worlds,
    by: &Sender<'_>,
    function: &str,
    args: &[Value],
) -> Result<Value, ContractError> {
    let done = match (function, args) {
        ("set", [Value::Handle(world), Value::Bytes(listeners)]) => {
            worlds.set_listeners(by, *world, listeners)
        }
        ("remove", [Value::Bytes(ids)]) => worlds.remove_listeners(by, ids),
        ("emit", [Value::Handle(world), Value::Bytes(made)]) => {
            worlds.emit_vibrations(by, *world, made)
        }
        _ => return Err(bad(function)),
    };
    done.map(|()| Value::Unit).map_err(failed)
}

/// Answers `host:paths/query`.
fn paths(
    worlds: &Worlds,
    by: &Sender<'_>,
    function: &str,
    args: &[Value],
) -> Result<Value, ContractError> {
    let ("find", [Value::Handle(world), Value::Bytes(queries)]) = (function, args) else {
        return Err(bad(function));
    };
    let ticket = worlds.ask_paths(by, *world, queries).map_err(failed)?;
    Ok(Value::U64(ticket))
}

/// Answers `host:mobs/ground`.
pub(crate) fn ground(
    worlds: &Worlds,
    function: &str,
    args: &[Value],
) -> Result<Value, ContractError> {
    match (function, args) {
        ("find-path", [Value::Handle(world), Value::Bytes(query)]) => worlds
            .ground_path(*world, query)
            .map(Value::Bytes)
            .map_err(failed),
        (
            "block",
            [
                Value::Handle(world),
                Value::S32(x),
                Value::S32(y),
                Value::S32(z),
            ],
        ) => worlds
            .ground_block(*world, [*x, *y, *z])
            .map(Value::U8)
            .map_err(failed),
        _ => Err(bad(function)),
    }
}

/// The contracts that [`query`] answers.
pub(crate) const QUERIES: [&str; 5] = [
    "host:paths/query",
    "host:sensors/query",
    "host:rays/query",
    "host:vibrations/listen",
    "host:vibrations/emit",
];

/// Answers the contracts that ask about a world.
pub(crate) fn query(
    worlds: &Worlds,
    by: &Sender<'_>,
    contract: &str,
    function: &str,
    args: &[Value],
) -> Result<Value, ContractError> {
    match contract {
        "host:paths/query" => paths(worlds, by, function, args),
        "host:sensors/query" => sensors(worlds, by, function, args),
        "host:vibrations/listen" | "host:vibrations/emit" => vibrations(worlds, by, function, args),
        _ => rays(worlds, by, function, args),
    }
}

/// The answer to an HTTP request that reached the plugin.
pub(crate) fn respond(
    worlds: &Worlds,
    plugin: &str,
    request: u64,
    response: &[u8],
) -> Result<Value, ContractError> {
    let response = orewyn_shared::world::db::decode(response)
        .ok_or_else(|| failed("the response is not valid"))?;
    done(worlds.http_respond(plugin, request, response))
}
