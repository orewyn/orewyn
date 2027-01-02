//! What a client did, from the bindings to the SDK's types. A new client
//! event adds one arm here.

use core::time::Duration;

use super::Raised;
use super::answers::{self, PlayerSignAnswer};
use super::change::PlayerSwapHands;
use super::chat::PlayerChat;
use super::click;
use super::command::{
    CommandCall, CommandHeard, CommandSource, Origin, PlayerCommand, PlayerCommandSuggest,
};
use super::custom_click;
use super::dialog::{DialogValue, PlayerDialogAnswer};
use super::interaction::{PlayerHeldSlot, PlayerPayload};
use super::menu;
use super::message_click;
use super::player::PlayerPong;
use super::resource_pack;
use super::screen;
use super::set_command::{CommandBlockMode, CommandHolder, PlayerSetCommand};
use crate::Uuid;
use crate::cmd::{Arg, Entity, Profile, Range};
use crate::handles::PlayerHandle;
use crate::world::orewyn::player::events as pe;

/// The typed event of a command of standard input or RCON.
pub(super) fn console(c: pe::ConsoleCommand) -> Raised {
    let call = c.command.call.as_ref();
    let sender = call.and_then(|call| call.source.sender.as_ref());
    let sender = sender.and_then(|e| e.player).map(PlayerHandle::from_wit);
    command(sender, Some(c.console), 0, c.command)
}

fn command(
    player: Option<PlayerHandle>,
    console: Option<u32>,
    seq: u64,
    event: pe::CommandEvent,
) -> Raised {
    Raised::PlayerCommand(PlayerCommand {
        player,
        console,
        seq,
        line: event.line,
        call: event.call.map(command_call),
        sign: event.sign.map(|b| [b.x, b.y, b.z]).map(Into::into),
    })
}

/// The typed event of a client event.
pub(super) fn client(c: pe::ClientEvent) -> Raised {
    let player = PlayerHandle::from_wit(c.player);
    match c.action {
        pe::ClientAction::Movement(m) => super::player::moved(player, c.seq, &m),
        pe::ClientAction::VehicleMove(m) => super::ride::moved(player, c.seq, m),
        pe::ClientAction::Pong(id) => Raised::PlayerPong(PlayerPong {
            player,
            seq: c.seq,
            id,
        }),
        pe::ClientAction::Connection(c2) => super::connection::raised(player, c.seq, &c2),
        a @ (pe::ClientAction::Swing
        | pe::ClientAction::Dig(_)
        | pe::ClientAction::UseOnBlock(_)
        | pe::ClientAction::UseItem(_)) => click::raised(player, c.seq, &a, c.click),
        pe::ClientAction::SwapHands => {
            Raised::PlayerSwapHands(PlayerSwapHands { player, seq: c.seq })
        }
        pe::ClientAction::Attack(target) => super::hit::attack(player, c.seq, target),
        pe::ClientAction::InteractEntity(used) => super::hit::interact(player, c.seq, used),
        pe::ClientAction::HeldSlot(slot) => Raised::PlayerHeldSlot(PlayerHeldSlot {
            player,
            seq: c.seq,
            slot,
        }),
        pe::ClientAction::Payload(p) => Raised::PlayerPayload(PlayerPayload {
            player,
            seq: c.seq,
            channel: p.channel,
            data: p.data,
        }),
        a @ (pe::ClientAction::ContainerClick(_)
        | pe::ClientAction::ContainerOpen(_)
        | pe::ClientAction::ContainerCraft(_)
        | pe::ClientAction::ContainerDrag(_)
        | pe::ClientAction::ContainerClose(_)) => screen::raised(player, c.seq, a),
        a @ (pe::ClientAction::MenuClick(_)
        | pe::ClientAction::MenuClosed(_)
        | pe::ClientAction::MenuText(_)
        | pe::ClientAction::MenuTrade(_)) => menu::raised(player, c.seq, a),
        pe::ClientAction::DialogAnswer(a) => dialog(player, c.seq, a),
        pe::ClientAction::SignAnswer(a) => sign(player, c.seq, a),
        pe::ClientAction::AnswerRefused(a) => answers::refused(player, c.seq, a),
        pe::ClientAction::SetCommand(a) => set_command(player, c.seq, a),
        pe::ClientAction::MessageClick(a) => message_click::raised(player, c.seq, a),
        pe::ClientAction::CustomClick(a) => custom_click::raised(player, c.seq, a),
        pe::ClientAction::ResourcePack(a) => resource_pack::raised(player, c.seq, a),
        pe::ClientAction::Command(c2) => command(Some(player), None, c.seq, c2),
        pe::ClientAction::CommandSuggest(s) => suggest(player, c.seq, s),
        pe::ClientAction::Chat(message) => Raised::PlayerChat(PlayerChat {
            player,
            seq: c.seq,
            message: message.text,
            signed: message.signed,
            id: message.id,
        }),
    }
}

fn suggest(player: PlayerHandle, seq: u64, s: pe::CommandSuggest) -> Raised {
    Raised::PlayerCommandSuggest(PlayerCommandSuggest {
        player,
        seq,
        ticket: s.ticket,
        line: s.line,
        pattern: s.pattern,
        argument: s.argument,
        typed: s.typed,
    })
}

fn dialog(player: PlayerHandle, seq: u64, a: pe::DialogAnswer) -> Raised {
    let values = a.values.into_iter();
    Raised::PlayerDialogAnswer(PlayerDialogAnswer {
        player,
        seq,
        plugin: a.plugin,
        dialog: a.dialog,
        button: a.button,
        values: values.map(|(key, v)| (key, dialog_value(v))).collect(),
    })
}

fn sign(player: PlayerHandle, seq: u64, a: pe::SignAnswer) -> Raised {
    let mut lines = a.lines.into_iter();
    Raised::PlayerSignAnswer(PlayerSignAnswer {
        player,
        seq,
        plugin: a.plugin,
        editor: a.editor,
        lines: core::array::from_fn(|_| lines.next().unwrap_or_default()),
    })
}

fn set_command(player: PlayerHandle, seq: u64, a: pe::CommandSet) -> Raised {
    let holder = match a.holder {
        pe::CommandHolder::Block(b) => CommandHolder::Block {
            pos: [b.position.x, b.position.y, b.position.z].into(),
            mode: match b.mode {
                pe::CommandBlockMode::Chain => CommandBlockMode::Chain,
                pe::CommandBlockMode::Repeating => CommandBlockMode::Repeating,
                pe::CommandBlockMode::Impulse => CommandBlockMode::Impulse,
            },
            conditional: b.conditional,
            always_active: b.always_active,
        },
        pe::CommandHolder::Cart(uuid) => CommandHolder::Cart(Uuid::sent(&uuid)),
    };
    Raised::PlayerSetCommand(PlayerSetCommand {
        player,
        seq,
        holder,
        world: a.world,
        command: a.command,
        track_output: a.track_output,
    })
}

fn dialog_value(v: pe::DialogValue) -> DialogValue {
    match v {
        pe::DialogValue::Text(t) => DialogValue::Text(t),
        pe::DialogValue::Flag(b) => DialogValue::Flag(b),
        pe::DialogValue::Number(n) => DialogValue::Number(n),
    }
}

fn entity(e: pe::CommandEntity) -> Entity {
    let (x, y, z) = e.position;
    Entity {
        uuid: Uuid::sent(&e.uuid),
        kind: e.kind,
        position: [x, y, z].into(),
        world: e.world,
        rotation: [e.rotation.0, e.rotation.1].into(),
        player: e.player.map(PlayerHandle::from_wit),
    }
}

fn profile(p: pe::CommandProfile) -> Profile {
    Profile {
        uuid: Uuid::sent(&p.uuid),
        name: p.name,
        player: p.player.map(PlayerHandle::from_wit),
    }
}

fn command_call(call: pe::CommandCall) -> CommandCall {
    let value = |v| match v {
        pe::CommandValue::Text(t) => Arg::Text(t),
        pe::CommandValue::Int(i) => Arg::Int(i),
        pe::CommandValue::Flag(b) => Arg::Bool(b),
        pe::CommandValue::Players(p) => {
            Arg::Players(p.into_iter().map(PlayerHandle::from_wit).collect())
        }
        pe::CommandValue::Position((x, y, z)) => Arg::Position([x, y, z].into()),
        pe::CommandValue::Rotation((yaw, pitch)) => Arg::Rotation([yaw, pitch].into()),
        pe::CommandValue::Pair((x, z)) => Arg::Pair([x, z]),
        pe::CommandValue::Range((min, max)) => Arg::Range(Range { min, max }),
        pe::CommandValue::Decimal(d) => Arg::Decimal(d),
        // A tick is 50 milliseconds.
        pe::CommandValue::Duration(t) => Arg::Duration(Duration::from_millis(u64::from(t) * 50)),
        pe::CommandValue::Entities(all) => Arg::Entities(all.into_iter().map(entity).collect()),
        pe::CommandValue::Profiles(all) => Arg::Profiles(all.into_iter().map(profile).collect()),
        pe::CommandValue::Absent => Arg::Absent,
        pe::CommandValue::Holders(names) => Arg::Holders(names),
    };
    let source = call.source;
    let (x, y, z) = source.position;
    let source = CommandSource {
        sender: source.sender.map(entity),
        executor: source.executor.map(entity),
        world: source.world,
        position: [x, y, z].into(),
        rotation: [source.rotation.0, source.rotation.1].into(),
        eyes: source.eyes,
        level: source.level,
        origin: Origin(source.origin),
        heard: match source.heard {
            pe::CommandHeard::All => CommandHeard::All,
            pe::CommandHeard::NoFailures => CommandHeard::NoFailures,
            pe::CommandHeard::Nothing => CommandHeard::Nothing,
        },
    };
    CommandCall {
        source,
        pattern: call.pattern,
        args: call.args.into_iter().map(value).collect(),
        message: call.message.as_deref().map(Uuid::sent),
    }
}
