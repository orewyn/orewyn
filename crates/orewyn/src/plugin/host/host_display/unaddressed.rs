//! The calls of `host:display/write` whose arguments do not start with a player.

use super::{failed, tab, text};
use crate::kernel::{Sender, Success, Worlds};
use crate::plugin::contracts::{ContractError, Value};
use crate::plugin::host::host_commands::{heard_of, uuid};
use crate::plugin::host::host_worlds::done;

/// The most bytes of what a command says that it changed.
const MAX_REPORT: usize = 32 * 1024;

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
        ("suggest", [Value::U32(ticket), Value::Str(lines)]) => {
            done(worlds.suggest(by, *ticket, lines.clone()))
        }
        ("answer-console", [Value::U32(console), Value::Bytes(bytes)]) => {
            done(worlds.console_answer(by, *console, text(worlds, bytes)?.to_plain()))
        }
        ("command-result", [Value::U32(console), Value::S32(value)]) => {
            done(worlds.command_result(by, *console, *value))
        }
        ("command-wait", [Value::U32(console)]) => done(worlds.command_wait(by, *console)),
        ("command-done", [Value::U32(console)]) => done(worlds.command_done(by, *console)),
        (
            "command-success",
            [
                Value::Str(sender),
                Value::Str(executor),
                Value::Str(world),
                Value::U8(heard),
                Value::U32(console),
                Value::Bytes(bytes),
            ],
        ) => {
            let text = text(worlds, bytes)?;
            if text.to_plain().len() > MAX_REPORT {
                return Err(failed("the text of a command is at most 32 KiB"));
            }
            let report = Success {
                plugin: by.plugin.to_owned(),
                sender: uuid(sender)?,
                executor: uuid(executor)?,
                world: world.clone(),
                heard: heard_of(*heard),
                console: *console,
                text,
            };
            done(worlds.command_success(by, report))
        }
        _ => crate::plugin::host::host_links::call(worlds, by, function, args),
    }
}
