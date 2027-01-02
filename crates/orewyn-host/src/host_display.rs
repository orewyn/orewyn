//! The host contract `host:display`: styled messages, the action bar,
//! titles, boss bars, the scoreboard, particles, sounds and the tab list ([ADR-0094](../../../docs/adr/ADR-0094-host-display.md)).

use crate::kernel::{ClientOp, Sender, Worlds};
use crate::model::{CombatCommand, PlayerCommand, Text, TitlePart};
use crate::plugin::contracts::{ContractError, Handle, Value};
use crate::plugin::host::host_api::{bad, failed};
use crate::plugin::host::host_worlds::done;
use crate::plugin::host::{host_hidden, host_items};

pub(super) mod board;
mod chat_words;
mod disguise;
pub(super) mod environment;
mod fakes;
pub(super) mod particles;
pub(super) mod sound;
mod tab;
mod unaddressed;

use particles::batch;
pub(crate) use unaddressed::unaddressed;

/// A text of the SDK's wire form.
pub(super) fn text(worlds: &Worlds, bytes: &[u8]) -> Result<Text, ContractError> {
    host_items::text(&worlds.item_data().unwrap_or_default().table, bytes)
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

/// Reads lines: each a four-byte length and a text of at most `max` bytes.
fn texts(worlds: &Worlds, mut bytes: &[u8], max: usize) -> Result<Vec<Text>, ContractError> {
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
        out.push(text(worlds, line)?);
        bytes = rest;
    }
    Ok(out)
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
    if let Some(done) = disguise::call(worlds, by, function, player, rest) {
        return done;
    }
    if let Some(done) = sound::call(worlds, by, function, player, rest) {
        return done.map(|()| Value::Unit);
    }
    if let Some(done) = chat_words::call(worlds, by, function, player, rest) {
        return done.map(|()| Value::Unit);
    }
    if let Some(done) = tab::call(worlds, by, function, player, rest) {
        return done.map(|()| Value::Unit);
    }
    if let Some(done) = fakes::call(worlds, by, function, player, rest) {
        return done.map(|()| Value::Unit);
    }
    if let Some(done) = environment::call(worlds, by, function, player, rest) {
        return done.map(|()| Value::Unit);
    }
    if let Some(command) = board::command(worlds, by, function, rest) {
        return show(worlds, by, player, command?);
    }
    if function == "teleport-particles" {
        return done(worlds.client_op(by, player, ClientOp::TeleportParticles));
    }
    if function == "totem" {
        return totem(worlds, by, player, rest);
    }
    let command = match (function, rest) {
        ("message", [Value::Bytes(t)]) => {
            let items = worlds.item_data().unwrap_or_default();
            let mut message = host_items::message(&items.table, t)?;
            message.stamp_clicks(by.plugin);
            PlayerCommand::Message(message)
        }
        ("action-bar", [Value::Bytes(t)]) => PlayerCommand::ActionBar(text(worlds, t)?),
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
            title: text(worlds, title)?,
            subtitle: text(worlds, subtitle)?,
            times: [ticks(*fade_in), ticks(*stay), ticks(*fade_out)],
        },
        ("clear-title", []) => PlayerCommand::ClearTitle,
        ("hide-title", []) => PlayerCommand::TitlePart(TitlePart::Clear),
        ("set-title", [Value::Bytes(t)]) => {
            PlayerCommand::TitlePart(TitlePart::Title(text(worlds, t)?))
        }
        ("set-subtitle", [Value::Bytes(t)]) => {
            PlayerCommand::TitlePart(TitlePart::Subtitle(text(worlds, t)?))
        }
        ("title-times", [Value::U32(fade_in), Value::U32(stay), Value::U32(fade_out)]) => {
            let times = [ticks(*fade_in), ticks(*stay), ticks(*fade_out)];
            PlayerCommand::TitlePart(TitlePart::Times(times))
        }
        (
            "boss-bar",
            [
                Value::U32(bar),
                Value::Bytes(name),
                Value::U32(progress),
                Value::Str(color),
                Value::U8(notches),
            ],
        ) => boss_bar(by, *bar, text(worlds, name)?, *progress, color, *notches)?,
        ("remove-boss-bar", [Value::U32(bar)]) => PlayerCommand::RemoveBossBar(bar_id(by, *bar)),
        ("particles", [Value::Bytes(b)]) => batch(worlds, b)?,
        (f, _) => return Err(bad(f)),
    };
    show(worlds, by, player, command)
}

/// The tilt of a hurt that seems to come from `direction`, clockwise from ahead. The
/// client counts from a quarter turn on.
pub(crate) fn tilt(direction: f32) -> Result<PlayerCommand, ContractError> {
    if !direction.is_finite() {
        return Err(failed("a direction is a finite number of degrees"));
    }
    let yaw = (direction + 90.0).rem_euclid(360.0);
    Ok(PlayerCommand::Combat(CombatCommand::Tilt(yaw)))
}

fn totem(
    worlds: &Worlds,
    by: &Sender<'_>,
    player: Handle,
    rest: &[Value],
) -> Result<Value, ContractError> {
    let [Value::Str(item)] = rest else {
        return Err(bad("totem"));
    };
    let items = worlds.item_data().unwrap_or_default();
    let Some(kind) = items.table.get(item) else {
        return Err(failed(format!("no item `{item}`")));
    };
    done(worlds.client_op(by, player, ClientOp::Totem(kind.name.clone())))
}

fn show(
    worlds: &Worlds,
    by: &Sender<'_>,
    player: Handle,
    command: PlayerCommand,
) -> Result<Value, ContractError> {
    done(worlds.client_op(by, player, ClientOp::Show(command)))
}
