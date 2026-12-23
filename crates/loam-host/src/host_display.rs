//! The host contract `host:display`: styled messages, the action bar,
//! titles, boss bars, the sidebar, teams and particles ([ADR 0118](../../../docs/adr/0118-host-display.md)).

use loam_contracts::{ContractError, Handle, Value};
use loam_kernel::{ClientOp, Sender, Worlds};
use loam_model::particles::{ParticleBatch, ParticleData};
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

/// The most lines the sidebar shows.
const SIDEBAR_LINES: usize = 15;

/// Reads the sidebar's lines: each a four-byte length and a text.
fn lines(mut bytes: &[u8]) -> Result<Vec<Text>, ContractError> {
    let mut out = Vec::new();
    while !bytes.is_empty() {
        let (len, rest) = bytes
            .split_first_chunk::<4>()
            .ok_or_else(|| failed("a sidebar line's length is cut short"))?;
        let len = usize::try_from(u32::from_le_bytes(*len)).unwrap_or(usize::MAX);
        let (line, rest) = rest
            .split_at_checked(len)
            .ok_or_else(|| failed("a sidebar line is cut short"))?;
        out.push(text(line)?);
        bytes = rest;
    }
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
    let tag = loam_model::hash_bytes(by.plugin.as_bytes()) as u32;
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

/// The most particles one call shows.
const MAX_PARTICLES: u32 = 1000;

/// `x y z dx dy dz`, all finite.
fn particle(name: &str, at: &str, count: u32) -> Result<PlayerCommand, ContractError> {
    let bad = || failed(format!("`{at}` is not `x y z dx dy dz`"));
    let n: Vec<f64> = at
        .split_whitespace()
        .map(str::parse::<f64>)
        .collect::<Result<_, _>>()
        .map_err(|_| bad())?;
    let [x, y, z, dx, dy, dz] = n.as_slice() else {
        return Err(bad());
    };
    if !n.iter().all(|v| v.is_finite()) {
        return Err(bad());
    }
    if count > MAX_PARTICLES {
        return Err(failed(format!(
            "at most {MAX_PARTICLES} particles a call, not {count}"
        )));
    }
    #[allow(
        clippy::cast_possible_truncation,
        reason = "a spread is an f32 on the wire"
    )]
    let spread = [*dx as f32, *dy as f32, *dz as f32];
    Ok(PlayerCommand::Particle {
        name: name.strip_prefix("minecraft:").unwrap_or(name).to_owned(),
        position: [*x, *y, *z],
        spread,
        count,
    })
}

/// A batch whose block states exist: an ID past the registry would end the
/// client's connection.
fn batch(worlds: &Worlds, bytes: &[u8]) -> Result<PlayerCommand, ContractError> {
    let batch = ParticleBatch::from_wire(bytes).map_err(failed)?;
    for style in &batch.styles {
        if let ParticleData::Block(state) = style.data {
            worlds.state_name(state).map_err(failed)?;
        }
    }
    Ok(PlayerCommand::Particles(batch))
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
        ("sidebar", [Value::Bytes(title), Value::Bytes(l)]) => PlayerCommand::Sidebar {
            title: text(title)?,
            lines: lines(l)?,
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
