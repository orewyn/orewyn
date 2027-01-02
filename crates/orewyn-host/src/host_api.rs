//! The host contracts: the host answers them itself, so each call knows which plugin made it.
use crate::kernel::{Sender, Worlds};
use crate::plugin::contracts::{self, ContractError, Handle, Value};
use crate::plugin::host::ctx::{Caller, Ctx};
use crate::plugin::host::{
    host_access, host_commands, host_data, host_maps, host_nbt, host_placeholders, host_players,
    host_plugin_data, host_queued, host_scoreboard, host_storage, host_world_read,
    host_world_settings, host_worlds,
};

pub(crate) use crate::plugin::host_contracts::{
    CLUSTER, DATA_PACKS, DATA_PACKS_MANAGE, DATABASE, HTTP_SEND, IMAGES, INSTANCE, JOBS, LEVEL,
    PROFILES, REGISTRY, SAVED_STRUCTURES, STRUCTURES, TELEMETRY, VANILLA_DATA, VIEWS,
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
    if contract == "host:inventory/write" {
        // It compares what the plugin writes with what the call was shown.
        let shown = data.reading.of(worlds, &data.caller.plugin);
        let by = sender(&data.caller);
        return crate::plugin::host::host_inventory::write(worlds, &shown, &by, function, args);
    }
    // `add` answers whether the key was missing, so it asks what the call reads. The kernel
    // checks again when it writes the file.
    let viewed = read || contract == "host:settings/write";
    let view = viewed.then(|| data.reading.of(worlds, &data.caller.plugin));
    let worlds = view.as_deref().unwrap_or(worlds);
    call(worlds, &data.caller, contract, function, args)
}

fn sender(caller: &Caller) -> Sender<'_> {
    Sender {
        plugin: &caller.plugin,
        call: caller.call,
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
        ("host:worlds/read", f @ ("all" | "default-world" | "lookup"), args) => {
            host_world_read::directory(worlds, f, args)
        }
        (
            "host:worlds/read",
            f @ ("weather" | "difficulty" | "rule" | "border"),
            [Value::Handle(w), rest @ ..],
        ) => host_world_settings::get(worlds, f, *w, rest),
        ("host:worlds/read", f, [Value::Handle(h)]) => host_world_read::read(worlds, f, *h),
        (c, f, a) if changes_worlds(c) => host_worlds::call(worlds, &by, contract, f, a),
        ("host:storage/write", f, args) => host_storage::call(worlds, &by, f, args),
        (c, f, args) if host_queued::QUERIES.contains(&c) => {
            host_queued::query(worlds, &by, contract, f, args)
        }
        ("host:mobs/ground", f, args) => host_queued::ground(worlds, f, args),
        (REGISTRY, f, args) => crate::plugin::host::host_registry::call(worlds, f, args),
        ("host:loot/tables" | "host:recipes/edit" | "host:advancements/tree", f, args) => {
            host_data::call(worlds, &by, contract, f, args)
        }
        (_, f, [Value::Handle(p), rest @ ..]) if host_players::of_a_player(contract) => {
            player(worlds, &by, contract, f, *p, rest)
        }
        ("host:schedule/timers", f, args) => host_queued::timers(worlds, &by, f, args),
        ("host:commands/run", f, args) => host_commands::call(worlds, &by, f, args),
        ("host:blocks/read", "state-id", [Value::Str(s)]) => {
            worlds.state_id(s).map(Value::U32).map_err(failed)
        }
        ("host:blocks/read", f @ ("state-name" | "block-entity-type"), [Value::U32(id)]) => {
            crate::plugin::host::host_blocks::of_state(worlds, f, *id)
        }
        ("host:blocks/read", f @ ("fetch" | "find-points"), [Value::Handle(w), rest @ ..]) => {
            crate::plugin::host::host_blocks::ask(worlds, &by, f, *w, rest)
        }
        ("host:blocks/read", f, [Value::Handle(w), rest @ ..]) => {
            crate::plugin::host::host_blocks::call(worlds, f, *w, rest)
        }
        ("host:blocks/write", "set", [Value::Handle(w), Value::Bytes(b), Value::Bool(updates)]) => {
            crate::plugin::host::host_blocks::write(worlds, &by, *w, b, *updates)
        }
        ("host:blocks/write", f, [Value::Handle(w), Value::Bytes(b)]) => {
            crate::plugin::host::host_blocks::write_bytes(worlds, &by, f, *w, b)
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
        ("host:inventory/read", f, args) => {
            crate::plugin::host::host_inventory::answer(worlds, &by, f, args)
        }
        ("host:settings/read" | "host:settings/write", f, args) => {
            crate::plugin::host::host_settings::call(worlds, &caller.plugin, f, args)
        }
        _ => stored(worlds, &by, contract, function, args),
    }
}

/// The other contracts: old chunks, values on chunks and blocks, placeholders, any entity.
fn stored(
    worlds: &Worlds,
    by: &Sender<'_>,
    contract: &str,
    function: &str,
    args: &[Value],
) -> Result<Value, ContractError> {
    match contract {
        "host:entities/any" => {
            crate::plugin::host::host_entities::any::call(worlds, by, function, args)
        }
        "host:data/read" | "host:data/write" => host_plugin_data::call(worlds, by, function, args),
        "host:old-chunks/read" => {
            crate::plugin::host::host_old_chunks::call(worlds, function, args)
        }
        "host:nbt/read" | "host:nbt/write" => host_nbt::call(worlds, by, function, args),
        "host:nbt/player-read" | "host:nbt/player-write" => {
            host_nbt::player_call(worlds, by, function, args)
        }
        "host:nbt/path" => host_nbt::path(function, args),
        "host:placeholders/read" | "host:placeholders/write" => {
            host_placeholders::call(worlds, by, function, args)
        }
        "host:scoreboard/read" => host_scoreboard::read(worlds, function, args),
        "host:scoreboard/write" => host_scoreboard::write(worlds, by, function, args),
        "host:maps/write" => host_maps::call(worlds, by, function, args),
        "host:access/read" | "host:access/write" => host_access::call(worlds, by, function, args),
        "host:tests/run" => crate::plugin::host::host_tests::call(worlds, by, function, args),
        _ => crate::plugin::host::host_bulk::call(worlds, by, contract, function, args),
    }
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
    use crate::plugin::host::{host_clients, host_permissions, host_progress};
    let call = match contract {
        "host:progress/read" | "host:progress/write" => host_progress::call,
        "host:clients/read" | "host:clients/manage" => host_clients::call,
        "host:permissions/write" => host_permissions::call,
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
