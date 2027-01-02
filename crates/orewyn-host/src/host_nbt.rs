//! The host contracts `host:nbt/read` and `write`
//! ([ADR-0727](../../../docs/adr/ADR-0727-plugins-read-and-change-data-as-nbt.md)), and
//! `path`, which works on a value that the plugin holds
//! ([ADR-0769](../../../docs/adr/ADR-0769-plugins-use-nbt-paths-on-values-they-hold.md)),
//! and `player-read` and `player-write`, on the saved data of a player
//! ([ADR-3754](../../../docs/adr/ADR-3754-plugins-read-and-change-the-data-of-players-who-are-away.md)).

mod path;

use crate::kernel::{NbtTarget, Sender, Worlds};
use crate::model::{DataAction, NbtPath};
use crate::plugin::contracts::{ContractError, Value};
use crate::plugin::host::host_api::{bad, failed};
use crate::plugin::host::host_entities::any::uuid;

pub(crate) use path::call as path;

/// The longest value, path and storage ID of a call, in bytes.
const LONGEST_VALUE: usize = 64 * 1024;
const LONGEST_PATH: usize = 1024;
const LONGEST_ID: usize = 256;

/// Answers one call of `host:nbt/read` or `write`.
pub(crate) fn call(
    worlds: &Worlds,
    by: &Sender<'_>,
    function: &str,
    args: &[Value],
) -> Result<Value, ContractError> {
    let [
        Value::Bool(storage),
        Value::Str(name),
        Value::Str(path),
        rest @ ..,
    ] = args
    else {
        return Err(bad(function));
    };
    let target = if *storage {
        storage_id(name)?
    } else {
        NbtTarget::Entity(uuid(name)?)
    };
    queue(worlds, by, target, path, function, rest)
}

/// Answers one call of `host:nbt/player-read` or `player-write`.
pub(crate) fn player_call(
    worlds: &Worlds,
    by: &Sender<'_>,
    function: &str,
    args: &[Value],
) -> Result<Value, ContractError> {
    let [Value::Str(player), Value::Str(path), rest @ ..] = args else {
        return Err(bad(function));
    };
    let target = NbtTarget::Player(uuid(player)?);
    queue(worlds, by, target, path, function, rest)
}

fn queue(
    worlds: &Worlds,
    by: &Sender<'_>,
    target: NbtTarget,
    path: &str,
    function: &str,
    rest: &[Value],
) -> Result<Value, ContractError> {
    let path = parsed(path)?;
    let action = match (function, rest) {
        ("get", []) => DataAction::Get,
        ("remove", []) => DataAction::Remove,
        ("merge", [Value::Bytes(bytes)]) => DataAction::merge(sized(bytes)?).map_err(failed)?,
        ("set", [Value::Bytes(bytes)]) => DataAction::set(sized(bytes)?).map_err(failed)?,
        _ => return Err(bad(function)),
    };
    let ticket = worlds.queue_nbt(by, target, path, action).map_err(failed)?;
    Ok(if function == "get" {
        Value::U64(ticket)
    } else {
        Value::Unit
    })
}

fn parsed(path: &str) -> Result<NbtPath, ContractError> {
    if path.len() > LONGEST_PATH {
        return Err(failed(format!("a path is at most {LONGEST_PATH} bytes")));
    }
    NbtPath::parse(path).map_err(|e| failed(e.to_string()))
}

fn sized(bytes: &[u8]) -> Result<&[u8], ContractError> {
    if bytes.len() > LONGEST_VALUE {
        return Err(failed(format!("a value is at most {LONGEST_VALUE} bytes")));
    }
    Ok(bytes)
}

/// The storage that `id` names.
fn storage_id(id: &str) -> Result<NbtTarget, ContractError> {
    let named = crate::model::storage_id(id).filter(|_| id.len() <= LONGEST_ID);
    let (namespace, path) = named.ok_or_else(|| failed(format!("`{id}` is no storage ID")))?;
    Ok(NbtTarget::Storage {
        namespace: namespace.to_owned(),
        path: path.to_owned(),
    })
}
