//! The host contract `host:display`: styled messages, the action bar,
//! titles and boss bars ([ADR 0117](../../../docs/adr/0118-host-display.md)).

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

const COLORS: [&str; 7] = ["pink", "blue", "red", "green", "yellow", "purple", "white"];

/// The client's ID of a plugin's bar: the plugin's hash, then the bar
/// number, so two plugins never share a bar.
fn bar_id(by: &Sender<'_>, bar: u32) -> uuid::Uuid {
    uuid::Uuid::from_u64_pair(loam_model::hash_bytes(by.plugin.as_bytes()), u64::from(bar))
}

fn boss_bar(
    by: &Sender<'_>,
    bar: u32,
    name: Text,
    progress: u32,
    color: &str,
    notches: u8,
) -> Result<PlayerCommand, ContractError> {
    if !COLORS.contains(&color) {
        return Err(failed(format!("no boss bar colour `{color}`")));
    }
    if ![0, 6, 10, 12, 20].contains(&notches) {
        return Err(failed(format!(
            "a boss bar has 0, 6, 10, 12 or 20 notches, not {notches}"
        )));
    }
    #[allow(clippy::cast_precision_loss, reason = "at most 1000")]
    let progress = progress.min(1000) as f32 / 1000.0;
    Ok(PlayerCommand::BossBar {
        id: bar_id(by, bar),
        name,
        progress,
        color: color.to_owned(),
        notches,
    })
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
        (
            "boss-bar",
            [
                Value::U32(bar),
                Value::Bytes(name),
                Value::U32(progress),
                Value::Str(color),
                Value::U8(notches),
            ],
        ) => boss_bar(by, *bar, text(name)?, *progress, color, *notches)?,
        ("remove-boss-bar", [Value::U32(bar)]) => PlayerCommand::RemoveBossBar(bar_id(by, *bar)),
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
