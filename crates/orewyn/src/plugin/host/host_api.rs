//! The host contracts: worlds, player messages and the message bus. A
//! plugin imports them like any contract; the host answers them itself, so
//! each call knows which copy made it.

use crate::kernel::{Sender, Worlds};
use crate::model::Text;
use crate::plugin::contracts::{ContractError, Handle, Value};

use crate::plugin::host::ctx::{Caller, Ctx};
pub(crate) use crate::plugin::host::region_guard::outside_region;

pub(crate) use crate::plugin::host::host_contracts::{
    DATABASE, IMAGES, INSTANCE, REGISTRY, STRUCTURES,
};
pub use crate::plugin::host::host_contracts::{HOST_CONTRACTS, read_only};

pub(crate) fn failed(e: impl Into<String>) -> ContractError {
    ContractError::Failed(e.into())
}

pub(crate) fn bad(function: &str) -> ContractError {
    ContractError::BadCall(format!(
        "{function}: the arguments do not match the contract"
    ))
}

pub(crate) fn read_only_error(contract: &str, function: &str) -> ContractError {
    ContractError::Failed(format!(
        "{contract}.{function} is not read-only; a decide handler cannot call it"
    ))
}

/// Answers one call of a host contract, if the handler that runs may make it.
pub(crate) fn checked(
    worlds: &Worlds,
    data: &Ctx,
    contract: &str,
    function: &str,
    args: &[Value],
) -> Result<Value, ContractError> {
    if data.deciding && !read_only(contract, function) {
        return Err(read_only_error(contract, function));
    }
    call(worlds, &data.caller, contract, function, args)
}

/// Answers one call of a host contract.
///
/// # Errors
///
/// The refusal of the host, as the contract's error string.
pub fn call(
    worlds: &Worlds,
    caller: &Caller,
    contract: &str,
    function: &str,
    args: &[Value],
) -> Result<Value, ContractError> {
    let by = Sender {
        plugin: &caller.plugin,
        world: caller.world.as_deref(),
        region: caller.region,
    };
    outside_region(worlds, caller, args)?;
    match (contract, function, args) {
        ("host:worlds/read", "all", []) => Ok(Value::Str(worlds.list().join("\n"))),
        ("host:worlds/read", "lookup", [Value::Str(id)]) => worlds
            .row(id)
            .map(|r| Value::Handle(r.handle))
            .ok_or_else(|| failed(format!("no world `{id}`"))),
        ("host:worlds/read", f, [Value::Handle(h)]) => read(worlds, f, *h),
        ("host:worlds/manage" | "host:templates/write", f, args) => {
            crate::plugin::host::host_worlds::call(worlds, &by, contract, f, args)
        }
        ("host:storage/write", f, args) => {
            crate::plugin::host::host_storage::call(worlds, &by, f, args)
        }
        ("host:paths/query", f, args) => paths(worlds, &by, f, args),
        ("host:sensors/query", f, args) => sensors(worlds, &by, f, args),
        (REGISTRY, f, args) => crate::plugin::host::host_registry::call(worlds, f, args),
        ("host:loot/tables" | "host:recipes/edit", f, args) => data(worlds, &by, contract, f, args),
        ("host:players/message", "send", [Value::Handle(p), Value::Str(text)]) => worlds
            .message(&by, *p, Text::plain(text.clone()))
            .map(|()| Value::Unit)
            .map_err(failed),
        ("host:bus/send", f, args) => crate::plugin::host::host_queued::bus(worlds, &by, f, args),
        ("host:schedule/timers", f, args) => {
            crate::plugin::host::host_queued::timers(worlds, &by, f, args)
        }
        ("host:clients/read" | "host:clients/manage", f, [Value::Handle(p), rest @ ..]) => {
            crate::plugin::host::host_clients::call(worlds, &by, contract, f, *p, rest)
        }
        ("host:blocks/read", "state-id", [Value::Str(s)]) => {
            worlds.state_id(s).map(Value::U32).map_err(failed)
        }
        ("host:blocks/read", "state-name", [Value::U32(id)]) => {
            worlds.state_name(*id).map(Value::Str).map_err(failed)
        }
        ("host:blocks/read", "fetch", [Value::Handle(w), Value::Bytes(b)]) => {
            crate::plugin::host::host_blocks::fetch(worlds, &by, *w, b)
        }
        ("host:blocks/read", f, [Value::Handle(w), rest @ ..]) => {
            crate::plugin::host::host_blocks::call(worlds, f, *w, rest)
        }
        ("host:blocks/write", "set", [Value::Handle(w), Value::Bytes(b), Value::Bool(updates)]) => {
            crate::plugin::host::host_blocks::write(worlds, &by, *w, b, *updates)
        }
        ("host:blocks/write", "set-block-entities", [Value::Handle(w), Value::Bytes(b)]) => {
            crate::plugin::host::host_blocks::write_entities(worlds, &by, *w, b)
        }
        ("host:blocks/write", "wake", []) => {
            worlds.wake_later(&by).map(|()| Value::Unit).map_err(failed)
        }
        ("host:http/serve", "respond", [Value::U64(request), Value::Bytes(response)]) => {
            respond(worlds, &caller.plugin, *request, response)
        }
        (
            "host:dialogs/write"
            | "host:display/write"
            | "host:menus/write"
            | "host:npcs/write"
            | "host:entities/read"
            | "host:entities/write",
            f,
            args,
        ) => shown(worlds, caller, &by, contract, f, args),
        ("host:inventory/read" | "host:inventory/write", f, args) => {
            crate::plugin::host::host_inventory::call(worlds, &by, contract, f, args)
        }
        ("host:settings/read", f, args) => {
            crate::plugin::host::host_settings::call(worlds, &caller.plugin, f, args)
        }
        (_, f, _) => Err(bad(f)),
    }
}

/// The contracts about what players see: the first argument is the player or
/// the world, but for an answer to the console.
fn shown(
    worlds: &Worlds,
    caller: &Caller,
    by: &Sender<'_>,
    contract: &str,
    function: &str,
    args: &[Value],
) -> Result<Value, ContractError> {
    use crate::plugin::host::{host_dialogs, host_display, host_entities, host_npcs};
    let (first, rest) = match args {
        [Value::U32(console), Value::Bytes(text)] if function == "answer-console" => {
            return host_display::answer_console(worlds, by, *console, text);
        }
        [Value::Handle(first), rest @ ..] => (*first, rest),
        _ => return Err(bad(function)),
    };
    match contract {
        "host:display/write" => host_display::call(worlds, by, function, first, rest),
        "host:dialogs/write" | "host:menus/write" => {
            host_dialogs::screen(worlds, by, contract, function, first, rest)
        }
        "host:npcs/write" => host_npcs::call(worlds, by, function, first, rest),
        _ => host_entities::call(worlds, caller, function, first, rest),
    }
}

/// The answer to an HTTP request that reached the plugin.
fn respond(
    worlds: &Worlds,
    plugin: &str,
    request: u64,
    response: &[u8],
) -> Result<Value, ContractError> {
    let response = orewyn_shared::world::db::decode(response)
        .ok_or_else(|| failed("the response is not valid"))?;
    worlds
        .http_respond(plugin, request, response)
        .map(|()| Value::Unit)
        .map_err(failed)
}

fn read(worlds: &Worlds, function: &str, h: Handle) -> Result<Value, ContractError> {
    if function == "world-of" {
        let id = worlds
            .world_of(h)
            .ok_or_else(|| failed("not a live player handle"))?;
        return worlds
            .row(&id)
            .map(|r| Value::Handle(r.handle))
            .ok_or_else(|| failed("the world is gone"));
    }
    let (id, row) = worlds
        .row_of(h)
        .ok_or_else(|| failed("not a live world handle"))?;
    match function {
        "id" => Ok(Value::Str(id)),
        "kind" => Ok(Value::Str(
            if row.persistent {
                "persistent"
            } else {
                "temporary"
            }
            .to_owned(),
        )),
        "spawn" => Ok(Value::Str(format!(
            "{} {} {}",
            row.spawn.0, row.spawn.1, row.spawn.2
        ))),
        "player-count" => Ok(Value::U32(row.players)),
        "time" => Ok(Value::U64(worlds.day_time(&id))),
        other => Err(bad(other)),
    }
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

fn data(
    worlds: &Worlds,
    by: &Sender<'_>,
    contract: &str,
    function: &str,
    args: &[Value],
) -> Result<Value, ContractError> {
    match contract {
        "host:loot/tables" => crate::plugin::host::host_loot::call(worlds, by, function, args),
        _ => crate::plugin::host::host_recipes::call(worlds, by, function, args),
    }
}
