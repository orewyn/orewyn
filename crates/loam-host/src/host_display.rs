//! The host contract `host:display`: styled messages, the action bar and
//! titles ([ADR 0117](../../../docs/adr/0118-host-display.md)).

use loam_contracts::{ContractError, Handle, Value};
use loam_kernel::{ClientOp, Sender, Worlds};
use loam_model::{PlayerCommand, Text};

fn failed(e: impl Into<String>) -> ContractError {
    ContractError::Failed(e.into())
}

fn text(bytes: &[u8]) -> Result<Text, ContractError> {
    Text::from_wire(bytes).map_err(failed)
}

fn ticks(n: u32) -> i32 {
    i32::try_from(n).unwrap_or(i32::MAX)
}

/// Answers one call of `host:display/write`; the player handle is the first
/// argument of every function.
pub(crate) fn call(
    worlds: &Worlds,
    by: &Sender<'_>,
    function: &str,
    player: Handle,
    rest: &[Value],
) -> Result<Value, ContractError> {
    let command = match (function, rest) {
        ("message", [Value::Bytes(t)]) => PlayerCommand::Message(text(t)?),
        ("action-bar", [Value::Bytes(t)]) => PlayerCommand::ActionBar(text(t)?),
        (
            "title",
            [
                Value::Bytes(title),
                Value::Bytes(subtitle),
                Value::U32(fade_in),
                Value::U32(stay),
                Value::U32(fade_out),
            ],
        ) => PlayerCommand::Title {
            title: text(title)?,
            subtitle: text(subtitle)?,
            times: [ticks(*fade_in), ticks(*stay), ticks(*fade_out)],
        },
        ("clear-title", []) => PlayerCommand::ClearTitle,
        (f, _) => {
            return Err(ContractError::BadCall(format!(
                "{f}: the arguments do not match the contract"
            )));
        }
    };
    worlds
        .client_op(by, player, ClientOp::Show(command))
        .map(|()| Value::Unit)
        .map_err(failed)
}
