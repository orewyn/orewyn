//! The host contracts: worlds and player messages among them. A plugin imports them like
//! any contract; the host answers them itself, so each call knows which plugin made it.
use crate::kernel::{Sender, Worlds};
use crate::plugin::contracts::{self, ContractError, Handle, Value};
use crate::plugin::host::ctx::{Caller, Ctx};
use crate::plugin::host::{
    host_commands, host_data, host_placeholders, host_plugin_data, host_queued, host_storage,
    host_world_read, host_world_settings, host_worlds,
};

pub(crate) use crate::plugin::host_contracts::{
    CLUSTER, DATABASE, HTTP_SEND, IMAGES, INSTANCE, JOBS, LEVEL, PROFILES, REGISTRY, STRUCTURES,
    TELEMETRY, VANILLA_DATA, VIEWS,
};
pub use crate::plugin::host_contracts::{HOST_CONTRACTS, read_only};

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
    let read = read_only(contract, function);
    if data.deciding && !read {
        return Err(read_only_error(contract, function));
    }
    if contract == VIEWS {
        return crate::plugin::host::host_views::call(worlds, data, function, args);
    }
    let view = read.then(|| data.reading.of(worlds, &data.caller.plugin));
    let worlds = view.as_deref().unwrap_or(worlds);
    call(worlds, &data.caller, contract, function, args)
}

fn sender(caller: &Caller) -> Sender<'_> {
    Sender {
        plugin: &caller.plugin,
    }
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
    // The handlers of a read and a write contract are one: without this, a write function
    // runs under the read contract's permission.
    if !contracts::declares(contract, function) {
        return Err(bad(function));
    }
    let by = sender(caller);
    match (contract, function, args) {
        ("host:worlds/read", "all", []) => Ok(Value::Str(worlds.list().join("\n"))),
        ("host:worlds/read", "lookup", [Value::Str(id)]) => worlds
            .row(id)
            .map(|r| Value::Handle(r.handle))
            .ok_or_else(|| failed(format!("no world `{id}`"))),
        (
            "host:worlds/read",
            f @ ("weather" | "difficulty" | "rule" | "border"),
            [Value::Handle(w), rest @ ..],
        ) => host_world_settings::get(worlds, f, *w, rest),
        ("host:worlds/read", f, [Value::Handle(h)]) => host_world_read::read(worlds, f, *h),
        (c, f, a) if changes_worlds(c) => host_worlds::call(worlds, &by, contract, f, a),
        ("host:storage/write", f, args) => host_storage::call(worlds, &by, f, args),
        ("host:paths/query" | "host:sensors/query" | "host:rays/query", f, args) => {
            host_queued::query(worlds, &by, contract, f, args)
        }
        ("host:mobs/ground", f, args) => host_queued::ground(worlds, f, args),
        (REGISTRY, f, args) => crate::plugin::host::host_registry::call(worlds, f, args),
        ("host:loot/tables" | "host:recipes/edit" | "host:advancements/tree", f, args) => {
            host_data::call(worlds, &by, contract, f, args)
        }
        (_, f, [Value::Handle(p), rest @ ..]) if of_a_player(contract) => {
            player(worlds, &by, contract, f, *p, rest)
        }
        ("host:schedule/timers", f, args) => host_queued::timers(worlds, &by, f, args),
        ("host:commands/run", f, args) => host_commands::call(worlds, &by, f, args),
        ("host:blocks/read", "state-id", [Value::Str(s)]) => {
            worlds.state_id(s).map(Value::U32).map_err(failed)
        }
        ("host:blocks/read", "state-name", [Value::U32(id)]) => {
            worlds.state_name(*id).map(Value::Str).map_err(failed)
        }
        ("host:blocks/read", "fetch", [Value::Handle(w), Value::Bytes(b)]) => {
            crate::plugin::host::host_blocks::fetch(worlds, &by, *w, b)
        }
        (
            "host:blocks/read",
            "find-points",
            [
                Value::Handle(w),
                Value::S32(x),
                Value::S32(y),
                Value::S32(z),
                Value::U32(radius),
                Value::Str(kind),
            ],
        ) => worlds
            .find_points(&by, *w, [*x, *y, *z], *radius, kind)
            .map(Value::U64)
            .map_err(failed),
        ("host:blocks/read", f, [Value::Handle(w), rest @ ..]) => {
            crate::plugin::host::host_blocks::call(worlds, f, *w, rest)
        }
        ("host:blocks/write", "set", [Value::Handle(w), Value::Bytes(b), Value::Bool(updates)]) => {
            crate::plugin::host::host_blocks::write(worlds, &by, *w, b, *updates)
        }
        ("host:blocks/write", "set-block-entities", [Value::Handle(w), Value::Bytes(b)]) => {
            crate::plugin::host::host_blocks::write_entities(worlds, &by, *w, b)
        }
        ("host:blocks/write", f, [Value::Handle(w), rest @ ..]) => {
            crate::plugin::host::host_causes::call(worlds, &by, f, *w, rest)
        }
        ("host:blocks/write", "wake", []) => {
            worlds.wake_later(&by).map(|()| Value::Unit).map_err(failed)
        }
        ("host:http/serve", "respond", [Value::U64(request), Value::Bytes(response)]) => {
            host_queued::respond(worlds, &caller.plugin, *request, response)
        }
        ("host:display/write", f, args) if unaddressed(f) => {
            crate::plugin::host::host_display::unaddressed(worlds, &by, f, args)
        }
        (
            "host:dialogs/write"
            | "host:resource-packs/write"
            | "host:display/write"
            | "host:menus/write"
            | "host:npcs/write"
            | "host:entities/read"
            | "host:entities/write",
            f,
            [Value::Handle(h), rest @ ..],
        ) => shown(worlds, caller, &by, contract, f, *h, rest),
        ("host:inventory/read" | "host:inventory/write", f, args) => {
            crate::plugin::host::host_inventory::call(worlds, &by, contract, f, args)
        }
        ("host:settings/read" | "host:settings/write", f, args) => {
            crate::plugin::host::host_settings::call(worlds, &caller.plugin, f, args)
        }
        _ => stored(worlds, &by, contract, function, args),
    }
}

/// The contracts of what plugins store: old chunks, values on chunks and blocks, placeholders.
fn stored(
    worlds: &Worlds,
    by: &Sender<'_>,
    contract: &str,
    function: &str,
    args: &[Value],
) -> Result<Value, ContractError> {
    match contract {
        "host:data/read" | "host:data/write" => host_plugin_data::call(worlds, by, function, args),
        "host:old-chunks/read" => {
            crate::plugin::host::host_old_chunks::call(worlds, function, args)
        }
        "host:placeholders/read" | "host:placeholders/write" => {
            host_placeholders::call(worlds, by, function, args)
        }
        _ => Err(bad(function)),
    }
}

/// Whether every function of the contract names a player first.
fn of_a_player(contract: &str) -> bool {
    ["host:players/", "host:progress/", "host:clients/"]
        .iter()
        .any(|family| contract.starts_with(family))
}

/// The contracts about one player, who is the first argument.
fn player(
    worlds: &Worlds,
    by: &Sender<'_>,
    contract: &str,
    function: &str,
    player: Handle,
    rest: &[Value],
) -> Result<Value, ContractError> {
    use crate::plugin::host::{host_clients, host_players, host_progress};
    let call = match contract {
        "host:progress/read" | "host:progress/write" => host_progress::call,
        "host:clients/read" | "host:clients/manage" => host_clients::call,
        _ => host_players::call,
    };
    call(worlds, by, contract, function, player, rest)
}

/// Whether a call of `host:display/write` names no player first.
fn unaddressed(function: &str) -> bool {
    matches!(function, "answer-console" | "suggest" | "tab-header-all")
        || function.starts_with("command-")
        || function.contains("server-links")
}

/// The contracts about what players see: the first argument is the player or
/// the world.
fn shown(
    worlds: &Worlds,
    caller: &Caller,
    by: &Sender<'_>,
    contract: &str,
    function: &str,
    first: Handle,
    rest: &[Value],
) -> Result<Value, ContractError> {
    use crate::plugin::host::{host_dialogs, host_display, host_entities, host_npcs, host_packs};
    match contract {
        "host:display/write" => host_display::call(worlds, by, function, first, rest),
        "host:resource-packs/write" => host_packs::call(worlds, by, function, first, rest),
        "host:dialogs/write" | "host:menus/write" => {
            host_dialogs::screen(worlds, by, contract, function, first, rest)
        }
        "host:npcs/write" => host_npcs::call(worlds, by, function, first, rest),
        _ => host_entities::call(worlds, caller, function, first, rest),
    }
}

/// Whether [`host_worlds`] answers a contract.
fn changes_worlds(contract: &str) -> bool {
    contract.starts_with("host:saved-worlds/")
        || matches!(contract, "host:worlds/manage" | "host:templates/write")
}
