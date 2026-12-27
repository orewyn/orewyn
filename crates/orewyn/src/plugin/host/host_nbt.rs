//! The host contracts `host:nbt/read` and `write`
//! ([ADR-0715](../../../docs/adr/ADR-0715-plugins-read-and-change-data-as-nbt.md)).

use crate::kernel::{NbtTarget, Sender, Worlds};
use crate::model::{DataAction, value};
use crate::plugin::contracts::{ContractError, Value};
use crate::plugin::host::host_api::{bad, failed};
use crate::plugin::host::host_entities::any::uuid;
use crate::wire::Nbt;
use crate::wire::nbt::path::NbtPath;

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
    let [Value::Bool(storage), Value::Str(name), Value::Str(path), rest @ ..] = args else {
        return Err(bad(function));
    };
    let target = if *storage {
        storage_id(name)?
    } else {
        NbtTarget::Entity(uuid(name)?)
    };
    if path.len() > LONGEST_PATH {
        return Err(failed(format!("a path is at most {LONGEST_PATH} bytes")));
    }
    let path = NbtPath::parse(path).map_err(|e| failed(e.to_string()))?;
    let action = match (function, rest) {
        ("get", []) => DataAction::Get,
        ("remove", []) => DataAction::Remove,
        ("merge", [Value::Bytes(bytes)]) => match read(bytes)? {
            Nbt::Compound(c) => DataAction::Merge(c),
            _ => return Err(failed("`merge` takes a compound".to_owned())),
        },
        ("set", [Value::Bytes(bytes)]) => DataAction::Set(Box::new(read(bytes)?)),
        _ => return Err(bad(function)),
    };
    let ticket = worlds.queue_nbt(by, target, path, action).map_err(failed)?;
    Ok(if function == "get" {
        Value::U64(ticket)
    } else {
        Value::Unit
    })
}

fn read(bytes: &[u8]) -> Result<Nbt, ContractError> {
    if bytes.len() > LONGEST_VALUE {
        return Err(failed(format!("a value is at most {LONGEST_VALUE} bytes")));
    }
    value(bytes).map_err(failed)
}

/// The storage that `id` names; the namespace is `minecraft` without one. It becomes a
/// folder name, so it is never dots alone.
fn storage_id(id: &str) -> Result<NbtTarget, ContractError> {
    let (namespace, path) = id.split_once(':').unwrap_or(("minecraft", id));
    let word = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || "_-.".contains(c);
    let fine = id.len() <= LONGEST_ID
        && !namespace.chars().all(|c| c == '.')
        && namespace.chars().all(word)
        && !path.is_empty()
        && path.chars().all(|c| word(c) || c == '/');
    if !fine {
        return Err(failed(format!("`{id}` is no storage ID")));
    }
    Ok(NbtTarget::Storage {
        namespace: namespace.to_owned(),
        path: path.to_owned(),
    })
}
