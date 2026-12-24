//! The host contracts that answer later: `host:sensors/query` and `host:paths/query`.

use crate::kernel::{Sender, Worlds};
use crate::plugin::contracts::{ContractError, Value};
use crate::plugin::host::host_api::bad;

fn failed(e: impl Into<String>) -> ContractError {
    ContractError::Failed(e.into())
}

/// Answers `host:sensors/query`.
pub(super) fn sensors(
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
pub(super) fn paths(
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
