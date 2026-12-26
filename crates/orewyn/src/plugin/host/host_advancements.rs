//! The host contract `host:advancements/tree`
//! ([ADR-0392](../../../docs/adr/ADR-0392-plugins-add-advancements.md)).

use crate::kernel::{Sender, Worlds};
use crate::plugin::contracts::{ContractError, Value};
use crate::plugin::host::host_api::{bad, failed};

/// Answers one call.
pub(crate) fn call(
    worlds: &Worlds,
    by: &Sender<'_>,
    function: &str,
    args: &[Value],
) -> Result<Value, ContractError> {
    let ("add", [Value::Str(name), Value::Str(json)]) = (function, args) else {
        return Err(bad(function));
    };
    let added = worlds.add_advancement(by, name, json);
    added.map(|()| Value::Unit).map_err(failed)
}
