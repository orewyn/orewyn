//! Commands and what is asked about them, as the bindings have them.

use super::super::events::handle_to_wit;
use crate::kernel::events::wire::{
    CommandCall, CommandEntity, CommandProfile, CommandSource, CommandValue, ConsoleCommand, Heard,
};
use crate::model::CommandSuggest;
use crate::plugin::host::bindings::orewyn::player::events as pe;

pub(super) fn suggest(s: &CommandSuggest) -> pe::ClientAction {
    pe::ClientAction::CommandSuggest(pe::CommandSuggest {
        ticket: s.ticket,
        line: s.line.clone(),
        pattern: s.pattern.clone(),
        argument: s.argument.clone(),
        typed: s.typed.clone(),
    })
}

pub(in crate::convert) fn console_to_wit(c: &ConsoleCommand) -> pe::ConsoleCommand {
    pe::ConsoleCommand {
        console: c.console,
        command: command_event(&c.line, c.call.as_ref(), None),
    }
}

/// A command of a player: typed, or run by a click on the sign at `sign`.
pub(super) fn command(
    line: &str,
    call: Option<&CommandCall>,
    sign: Option<[i32; 3]>,
) -> pe::ClientAction {
    pe::ClientAction::Command(command_event(line, call, sign))
}

fn command_event(
    line: &str,
    call: Option<&CommandCall>,
    sign: Option<[i32; 3]>,
) -> pe::CommandEvent {
    pe::CommandEvent {
        line: line.to_owned(),
        call: call.map(|c| pe::CommandCall {
            pattern: c.pattern.clone(),
            args: c.args.iter().map(command_value).collect(),
            source: command_source(&c.source),
            message: c.message.map(|id| id.to_string()),
        }),
        sign: sign.map(super::block),
    }
}

fn command_source(s: &CommandSource) -> pe::CommandSource {
    let [x, y, z] = s.position;
    pe::CommandSource {
        sender: s.sender.as_ref().map(command_entity),
        executor: s.executor.as_ref().map(command_entity),
        world: s.world.clone(),
        position: (x, y, z),
        rotation: (s.rotation[0], s.rotation[1]),
        eyes: s.eyes,
        level: s.level,
        origin: s.origin,
        heard: match s.heard {
            Heard::All => pe::CommandHeard::All,
            Heard::NoFailures => pe::CommandHeard::NoFailures,
            Heard::Nothing => pe::CommandHeard::Nothing,
        },
    }
}

fn command_profile(p: &CommandProfile) -> pe::CommandProfile {
    pe::CommandProfile {
        uuid: p.uuid.clone(),
        name: p.name.clone(),
        player: p.player.map(handle_to_wit),
    }
}

fn command_entity(e: &CommandEntity) -> pe::CommandEntity {
    let [x, y, z] = e.position;
    pe::CommandEntity {
        uuid: e.uuid.clone(),
        kind: e.kind.clone(),
        position: (x, y, z),
        world: e.world.clone(),
        rotation: (e.rotation[0], e.rotation[1]),
        player: e.player.map(handle_to_wit),
    }
}

fn command_value(value: &CommandValue) -> pe::CommandValue {
    match value {
        CommandValue::Text(t) => pe::CommandValue::Text(t.clone()),
        CommandValue::Int(i) => pe::CommandValue::Int(*i),
        CommandValue::Bool(b) => pe::CommandValue::Flag(*b),
        CommandValue::Players(p) => {
            pe::CommandValue::Players(p.iter().map(|h| handle_to_wit(*h)).collect())
        }
        CommandValue::Position([x, y, z]) => pe::CommandValue::Position((*x, *y, *z)),
        CommandValue::Decimal(d) => pe::CommandValue::Decimal(*d),
        CommandValue::Duration(ticks) => pe::CommandValue::Duration(*ticks),
        CommandValue::Rotation([yaw, pitch]) => pe::CommandValue::Rotation((*yaw, *pitch)),
        CommandValue::Pair([x, z]) => pe::CommandValue::Pair((*x, *z)),
        CommandValue::Range(min, max) => pe::CommandValue::Range((*min, *max)),
        CommandValue::Entities(all) => {
            pe::CommandValue::Entities(all.iter().map(command_entity).collect())
        }
        CommandValue::Holders(names) => pe::CommandValue::Holders(names.clone()),
        CommandValue::Profiles(all) => {
            pe::CommandValue::Profiles(all.iter().map(command_profile).collect())
        }
        CommandValue::Absent => pe::CommandValue::Absent,
    }
}
