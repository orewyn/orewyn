//! `host:players/message`'s `relay`: a player's message of a command goes on
//! to a player, with its signature while its text is unchanged
//! ([ADR-2623](../../../../docs/adr/ADR-2623-command-messages-are-signed.md)).

use crate::kernel::{Sender, Worlds};
use crate::model::{ChatKind, ChatLine, CommandMessage};
use crate::plugin::contracts::{ContractError, Handle, Value};
use crate::plugin::host::host_api::{bad, failed};
use crate::plugin::host::host_display::text;
use crate::plugin::host::host_worlds::done;

pub(super) fn call(
    worlds: &Worlds,
    by: &Sender<'_>,
    player: Handle,
    args: &[Value],
) -> Result<Value, ContractError> {
    let [
        Value::Str(message),
        Value::U8(kind),
        Value::Bytes(name),
        Value::Bytes(target),
        Value::Str(content),
    ] = args
    else {
        return Err(bad("relay"));
    };
    let kind = ChatKind::ALL.get(usize::from(*kind));
    let kind = *kind.ok_or_else(|| failed("no such chat type".to_owned()))?;
    let said = uuid::Uuid::try_parse(message).ok();
    let said = said.and_then(|id| worlds.kept_message(id));
    let said = said.ok_or_else(|| failed("the message is not kept".to_owned()))?;
    let command = CommandMessage {
        kind,
        name: text(worlds, name)?,
        target: (!target.is_empty())
            .then(|| text(worlds, target))
            .transpose()?,
        content: content.clone(),
    };
    let line = ChatLine::of_command(command, Some(said));
    done(worlds.chat(by, player, line))
}
