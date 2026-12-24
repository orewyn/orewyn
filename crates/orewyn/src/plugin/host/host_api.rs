//! The host contracts: worlds, player messages and the message bus. A
//! plugin imports them like any contract; the host answers them itself, so
//! each call knows which copy made it.

use crate::kernel::{Sender, Worlds};
use crate::model::Text;
use crate::plugin::contracts::{ContractError, Handle, Value};

use crate::plugin::host::ctx::{Caller, Ctx};

/// The contract that the linker answers with the queue of the plugin.
pub(crate) const DATABASE: &str = "host:database/query";

/// The contract that the linker answers with the search thread.
pub(crate) const STRUCTURES: &str = "host:structures/query";

/// The contract that the linker answers with the render thread.
pub(crate) const IMAGES: &str = "host:images/render";

/// The contract that the linker answers with the facts of the instance.
pub(crate) const INSTANCE: &str = "host:instance/read";

/// Each host contract with the permission that its manifest must ask for.
pub const HOST_CONTRACTS: &[(&str, &str)] = &[
    ("host:log/log", "host:log/write"),
    ("host:worlds/read", "host:worlds/read"),
    ("host:worlds/manage", "host:worlds/manage"),
    ("host:players/message", "host:players/message"),
    ("host:bus/send", "host:bus/send"),
    ("host:clients/read", "host:clients/read"),
    ("host:clients/manage", "host:clients/manage"),
    ("host:settings/read", "host:settings/read"),
    ("host:display/write", "host:display/write"),
    ("host:dialogs/write", "host:dialogs/write"),
    ("host:menus/write", "host:menus/write"),
    ("host:npcs/write", "host:npcs/write"),
    ("host:blocks/read", "host:blocks/read"),
    ("host:blocks/write", "host:blocks/write"),
    ("host:loot/tables", "host:loot/write"),
    ("host:templates/write", "host:templates/write"),
    ("host:storage/write", "host:storage/write"),
    (DATABASE, "host:database/use"),
    (STRUCTURES, "host:structures/read"),
    (IMAGES, "host:images/render"),
    ("host:http/serve", "host:http/serve"),
    (INSTANCE, "host:instance/read"),
];

/// Whether a host contract function only reads. Decide may call these.
#[must_use]
pub fn read_only(contract: &str, function: &str) -> bool {
    if (contract, function) == ("host:blocks/read", "fetch") {
        return false;
    }
    if contract == "host:loot/tables" {
        return matches!(function, "vanilla" | "roll");
    }
    matches!(
        contract,
        "host:log/log"
            | "host:worlds/read"
            | "host:clients/read"
            | "host:settings/read"
            | "host:blocks/read"
            | INSTANCE
    )
}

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
        ("host:loot/tables", f, args) => crate::plugin::host::host_loot::call(worlds, &by, f, args),
        ("host:players/message", "send", [Value::Handle(p), Value::Str(text)]) => worlds
            .message(&by, *p, Text::plain(text.clone()))
            .map(|()| Value::Unit)
            .map_err(failed),
        ("host:bus/send", "send", [Value::Handle(to), Value::Bytes(payload)]) => worlds
            .bus_send(&by, *to, payload)
            .map(|()| Value::Unit)
            .map_err(failed),
        ("host:bus/send", "send-region", [Value::U64(to), Value::Bytes(payload)]) => worlds
            .bus_send_region(&by, *to, payload)
            .map(|()| Value::Unit)
            .map_err(failed),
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
            let response = orewyn_shared::world::db::decode(response)
                .ok_or_else(|| failed("the response is not valid"))?;
            worlds
                .http_respond(&caller.plugin, *request, response)
                .map(|()| Value::Unit)
                .map_err(failed)
        }
        ("host:display/write", f, [Value::Handle(p), rest @ ..]) => {
            crate::plugin::host::host_display::call(worlds, &by, f, *p, rest)
        }
        ("host:dialogs/write" | "host:menus/write", f, [Value::Handle(p), rest @ ..]) => {
            screen(worlds, &by, contract, f, *p, rest)
        }
        ("host:npcs/write", f, [Value::Handle(w), rest @ ..]) => {
            crate::plugin::host::host_npcs::call(worlds, &by, f, *w, rest)
        }
        ("host:settings/read", f, args) => {
            crate::plugin::host::host_settings::call(worlds, &caller.plugin, f, args)
        }
        (_, f, _) => Err(bad(f)),
    }
}

/// A call that shows a player a screen: a menu or a dialog.
fn screen(
    worlds: &Worlds,
    by: &Sender<'_>,
    contract: &str,
    function: &str,
    player: Handle,
    rest: &[Value],
) -> Result<Value, ContractError> {
    if contract == "host:dialogs/write" {
        crate::plugin::host::host_dialogs::call(worlds, by, function, player, rest)
    } else {
        crate::plugin::host::host_menus::call(worlds, by, function, player, rest)
    }
}

/// A region copy cannot reach a player of another region: the handle in
/// any argument must belong to its own region.
pub(crate) fn outside_region(
    worlds: &Worlds,
    caller: &Caller,
    args: &[Value],
) -> Result<(), ContractError> {
    if caller.region == 0 {
        return Ok(());
    }
    let own = (caller.world.clone().unwrap_or_default(), caller.region);
    for a in args {
        if let Value::Handle(h) = a
            && worlds.region_of(*h).is_some_and(|r| r != own)
        {
            return Err(failed("outside-region"));
        }
    }
    Ok(())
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
