//! The host contract `host:loot/tables`
//! ([ADR-0246](../../../docs/adr/ADR-0246-plugins-edit-loot-tables-through-keyed-edits.md)).

use crate::kernel::{Sender, Worlds};
use crate::plugin::contracts::{ContractError, Value};

use crate::plugin::host::host_api::{bad, failed};
use crate::plugin::host::written::written;

/// Answers one call.
pub(crate) fn call(
    worlds: &Worlds,
    by: &Sender<'_>,
    function: &str,
    args: &[Value],
) -> Result<Value, ContractError> {
    let Some(book) = worlds.loot_book() else {
        return Err(failed("this instance has no loot tables"));
    };
    let done = |r: Result<(), String>| r.map(|()| Value::Unit);
    match (function, args) {
        ("vanilla", [Value::Str(table)]) => book.vanilla(table).map(Value::Str),
        ("set", [Value::Str(table), Value::Str(json)]) => done(book.set(by.plugin, table, json)),
        ("add-pool", [Value::Str(table), Value::Str(name), Value::Str(json)]) => {
            done(book.add_pool(by.plugin, table, name, json))
        }
        ("roll", [Value::Str(table), Value::S64(seed)]) => written("the loot table", table)
            .and_then(|table| book.roll(&table, *seed))
            .map(Value::Str),
        _ => return Err(bad(function)),
    }
    .map_err(failed)
}
