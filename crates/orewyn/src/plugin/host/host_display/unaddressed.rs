//! The calls of `host:display/write` whose arguments do not start with a player.

use super::{failed, tab, text};
use crate::kernel::{Sender, Worlds};
use crate::plugin::contracts::{ContractError, Value};

/// Answers the calls of `host:display/write` whose arguments do not start with a player
/// that the other functions act on.
pub(crate) fn unaddressed(
    worlds: &Worlds,
    by: &Sender<'_>,
    function: &str,
    args: &[Value],
) -> Result<Value, ContractError> {
    match (function, args) {
        ("tab-header-all", _) => tab::header_all(worlds, by, args),
        ("suggest", [Value::U32(ticket), Value::Str(lines)]) => worlds
            .suggest(by, *ticket, lines.clone())
            .map(|()| Value::Unit)
            .map_err(failed),
        ("answer-console", [Value::U32(console), Value::Bytes(bytes)]) => worlds
            .console_answer(by, *console, text(worlds, bytes)?.to_plain())
            .map(|()| Value::Unit)
            .map_err(failed),
        ("command-result", [Value::U32(console), Value::S32(value)]) => worlds
            .command_result(by, *console, *value)
            .map(|()| Value::Unit)
            .map_err(failed),
        _ => crate::plugin::host::host_links::call(worlds, by, function, args),
    }
}
