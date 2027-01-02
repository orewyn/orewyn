//! The chat suggestion words of `host:display`
//! ([ADR-3734](../../../../../docs/adr/ADR-3734-plugins-add-chat-suggestion-words.md)).

use crate::kernel::{Sender, WordChange, Worlds};
use crate::plugin::contracts::{ContractError, Handle, Value};

use super::failed;

/// Answers the calls about chat words; `None` for any other call.
pub(super) fn call(
    worlds: &Worlds,
    by: &Sender<'_>,
    function: &str,
    player: Handle,
    rest: &[Value],
) -> Option<Result<(), ContractError>> {
    let change = match function {
        "add-chat-words" => WordChange::Add,
        "remove-chat-words" => WordChange::Remove,
        "set-chat-words" => WordChange::Set,
        _ => return None,
    };
    let [Value::Str(lines)] = rest else {
        return None;
    };
    Some(worlds.chat_words(by, player, change, lines).map_err(failed))
}
