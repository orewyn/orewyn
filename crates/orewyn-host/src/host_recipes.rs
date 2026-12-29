//! The host contract `host:recipes/edit`
//! ([ADR-0344](../../../docs/adr/ADR-0344-plugins-edit-recipes.md)).

use crate::kernel::{Sender, Worlds};
use crate::plugin::contracts::{ContractError, Value};
use crate::plugin::host::host_worlds::done;

use crate::plugin::host::host_api::{bad, failed};

/// Answers one call.
pub(crate) fn call(
    worlds: &Worlds,
    by: &Sender<'_>,
    function: &str,
    args: &[Value],
) -> Result<Value, ContractError> {
    let data = worlds.item_data().map_err(failed)?;
    let Some(edits) = data.edits.as_ref() else {
        return Err(failed("this instance has no recipes"));
    };
    done(match (function, args) {
        ("add", [Value::Str(id), Value::Str(json)]) => edits.add(by.plugin, id, json),
        ("remove", [Value::Str(id)]) => edits.remove(by.plugin, id),
        ("turn-on-vanilla", [Value::Str(kind)]) => edits.turn_on_vanilla(by.plugin, kind),
        _ => return Err(bad(function)),
    })
}
