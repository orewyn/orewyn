//! The host contract `host:display`: styled messages, the action bar,
//! titles, boss bars, the sidebar, teams, particles, sounds and the tab list ([ADR 0118](../../../docs/adr/0118-host-display.md)).

use crate::kernel::{ClientOp, Sender, Worlds};
use crate::model::{PlayerCommand, Text};
use crate::plugin::contracts::{ContractError, Handle, Value};
use crate::plugin::host::host_hidden;

mod fakes;
mod particles;
mod sound;
mod tab;

use particles::{batch, particle};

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
    uuid::Uuid::from_u64_pair(
        crate::model::hash_bytes(by.plugin.as_bytes()),
        u64::from(bar),
    )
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

/// The most lines the sidebar shows.
const SIDEBAR_LINES: usize = 15;

/// Reads lines: each a four-byte length and a text of at most `max` bytes.
fn texts(mut bytes: &[u8], max: usize) -> Result<Vec<Text>, ContractError> {
    let mut out = Vec::new();
    while !bytes.is_empty() {
        let (len, rest) = bytes
            .split_first_chunk::<4>()
            .ok_or_else(|| failed("a line's length is cut short"))?;
        let len = usize::try_from(u32::from_le_bytes(*len)).unwrap_or(usize::MAX);
        let (line, rest) = rest
            .split_at_checked(len)
            .ok_or_else(|| failed("a line is cut short"))?;
        if line.len() > max {
            return Err(failed(format!("a line is at most {max} bytes")));
        }
        out.push(text(line)?);
        bytes = rest;
    }
    Ok(out)
}

fn sidebar_lines(bytes: &[u8]) -> Result<Vec<Text>, ContractError> {
    let out = texts(bytes, usize::MAX)?;
    if out.len() > SIDEBAR_LINES {
        return Err(failed(format!(
            "the sidebar shows at most {SIDEBAR_LINES} lines, not {}",
            out.len()
        )));
    }
    Ok(out)
}

const TEAM_COLORS: [&str; 16] = [
    "black",
    "dark_blue",
    "dark_green",
    "dark_aqua",
    "dark_red",
    "dark_purple",
    "gold",
    "gray",
    "dark_gray",
    "blue",
    "green",
    "aqua",
    "red",
    "light_purple",
    "yellow",
    "white",
];

/// The client's name of a plugin's team: the plugin's hash, then the name,
/// so two plugins never share a team.
fn team_name(by: &Sender<'_>, team: &str) -> Result<String, ContractError> {
    if team.is_empty() || team.len() > 32 {
        return Err(failed("a team name has 1 to 32 bytes"));
    }
    #[allow(clippy::cast_possible_truncation, reason = "a short tag is enough")]
    let tag = crate::model::hash_bytes(by.plugin.as_bytes()) as u32;
    Ok(format!("{tag:08x}_{team}"))
}

fn team(
    by: &Sender<'_>,
    team: &str,
    [prefix, suffix]: [&[u8]; 2],
    color: &str,
    members: &str,
) -> Result<PlayerCommand, ContractError> {
    if !color.is_empty() && !TEAM_COLORS.contains(&color) {
        return Err(failed(format!("no team colour `{color}`")));
    }
    Ok(PlayerCommand::Team {
        name: team_name(by, team)?,
        prefix: text(prefix)?,
        suffix: text(suffix)?,
        color: color.to_owned(),
        members: members
            .lines()
            .filter(|m| !m.is_empty())
            .map(str::to_owned)
            .collect(),
    })
}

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
        ("answer-console", [Value::U32(console), Value::Bytes(bytes)]) => worlds
            .console_answer(by, *console, text(bytes)?.to_plain())
            .map(|()| Value::Unit)
            .map_err(failed),
        _ => crate::plugin::host::host_links::call(worlds, by, function, args),
    }
}

/// Answers one call of `host:display/write`, whose first argument is the player.
pub(crate) fn call(
    worlds: &Worlds,
    by: &Sender<'_>,
    function: &str,
    player: Handle,
    rest: &[Value],
) -> Result<Value, ContractError> {
    if let Some(done) = host_hidden::player(worlds, by, function, player, rest) {
        return done;
    }
    if let Some(done) = sound::call(worlds, by, function, player, rest) {
        return done.map(|()| Value::Unit);
    }
    if let Some(done) = tab::call(worlds, by, function, player, rest) {
        return done.map(|()| Value::Unit);
    }
    if let Some(done) = fakes::call(worlds, by, function, player, rest) {
        return done.map(|()| Value::Unit);
    }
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
        ("sidebar", [Value::Bytes(title), Value::Bytes(l)]) => PlayerCommand::Sidebar {
            title: text(title)?,
            lines: sidebar_lines(l)?,
        },
        ("clear-sidebar", []) => PlayerCommand::ClearSidebar,
        (
            "team",
            [
                Value::Str(name),
                Value::Bytes(prefix),
                Value::Bytes(suffix),
                Value::Str(color),
                Value::Str(members),
            ],
        ) => team(by, name, [prefix, suffix], color, members)?,
        ("remove-team", [Value::Str(name)]) => PlayerCommand::RemoveTeam(team_name(by, name)?),
        ("particle", [Value::Str(name), Value::Str(at), Value::U32(count)]) => {
            particle(name, at, *count)?
        }
        ("particles", [Value::Bytes(b)]) => batch(worlds, b)?,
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
