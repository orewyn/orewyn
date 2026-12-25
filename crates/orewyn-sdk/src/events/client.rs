//! What a client did, from the bindings to the SDK's types. A new client
//! event adds one arm here.

use core::time::Duration;

use super::Raised;
use super::change::PlayerSwapHands;
use super::chat::PlayerChat;
use super::command::{CommandCall, PlayerCommand, PlayerCommandSuggest};
use super::containers::{
    PlayerContainerClose, PlayerContainerCraft, PlayerContainerDrag, PlayerContainerOpen,
};
use super::custom_click;
use super::dialog::{DialogValue, PlayerDialogAnswer};
use super::interaction::{
    PlayerContainerClick, PlayerDig, PlayerHeldSlot, PlayerPayload, PlayerSwing, PlayerUseItem,
    PlayerUseOnBlock,
};
use super::menu;
use super::message_click;
use super::player::{PlayerMove, PlayerPong};
use super::resource_pack;
use super::sign_answer::PlayerSignAnswer;
use crate::cmd::{Arg, Entity, Profile};
use crate::handles::PlayerHandle;
use crate::world::orewyn::player::events as pe;

/// The typed event of a command of standard input or RCON.
pub(super) fn console(c: pe::ConsoleCommand) -> Raised {
    command(None, Some(c.console), 0, c.command)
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
        sign: event.sign.map(|b| [b.x, b.y, b.z]),
    })
}

/// The typed event of a client event.
pub(super) fn client(c: pe::ClientEvent) -> Raised {
    let player = PlayerHandle::from_wit(c.player);
    match c.action {
        pe::ClientAction::Movement(m) => Raised::PlayerMove(PlayerMove {
            player,
            seq: c.seq,
            position: m.position.map(|p| [p.x, p.y, p.z]),
            rotation: m.rotation.map(|r| [r.yaw, r.pitch]),
            on_ground: m.on_ground,
            horizontal_collision: m.horizontal_collision,
        }),
        pe::ClientAction::Pong(id) => Raised::PlayerPong(PlayerPong {
            player,
            seq: c.seq,
            id,
        }),
        pe::ClientAction::Connection(c2) => super::connection::raised(player, c.seq, &c2),
        pe::ClientAction::Swing => Raised::PlayerSwing(PlayerSwing { player, seq: c.seq }),
        pe::ClientAction::SwapHands => {
            Raised::PlayerSwapHands(PlayerSwapHands { player, seq: c.seq })
        }
        pe::ClientAction::Attack(target) => super::hit::attack(player, c.seq, target),
        pe::ClientAction::InteractEntity(used) => super::hit::interact(player, c.seq, used),
        pe::ClientAction::Dig(d) => Raised::PlayerDig(PlayerDig {
            player,
            seq: c.seq,
            stage: d.stage,
            block: [d.block.x, d.block.y, d.block.z],
            face: d.face,
        }),
        pe::ClientAction::UseOnBlock(u) => Raised::PlayerUseOnBlock(PlayerUseOnBlock {
            player,
            seq: c.seq,
            hand: u.hand,
            block: [u.block.x, u.block.y, u.block.z],
            face: u.face,
            cursor: [u.cursor.x, u.cursor.y, u.cursor.z],
            inside: u.inside,
        }),
        pe::ClientAction::UseItem(u) => Raised::PlayerUseItem(PlayerUseItem {
            player,
            seq: c.seq,
            hand: u.hand,
            rotation: [u.rotation.yaw, u.rotation.pitch],
        }),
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
        | pe::ClientAction::ContainerClose(_)) => screen(player, c.seq, a),
        a @ (pe::ClientAction::MenuClick(_)
        | pe::ClientAction::MenuClosed(_)
        | pe::ClientAction::MenuText(_)) => menu::raised(player, c.seq, a),
        pe::ClientAction::DialogAnswer(a) => dialog(player, c.seq, a),
        pe::ClientAction::SignAnswer(a) => sign(player, c.seq, a),
        pe::ClientAction::MessageClick(a) => message_click::raised(player, c.seq, a),
        pe::ClientAction::CustomClick(a) => custom_click::raised(player, c.seq, a),
        pe::ClientAction::ResourcePack(a) => resource_pack::raised(player, c.seq, a),
        pe::ClientAction::Command(c2) => command(Some(player), None, c.seq, c2),
        pe::ClientAction::CommandSuggest(s) => suggest(player, c.seq, s),
        pe::ClientAction::Chat(message) => Raised::PlayerChat(PlayerChat {
            player,
            seq: c.seq,
            message,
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

fn dialog_value(v: pe::DialogValue) -> DialogValue {
    match v {
        pe::DialogValue::Text(t) => DialogValue::Text(t),
        pe::DialogValue::Flag(b) => DialogValue::Flag(b),
        pe::DialogValue::Number(n) => DialogValue::Number(n),
    }
}

/// A click on, or the end of, an inventory screen.
fn screen(player: PlayerHandle, seq: u64, action: pe::ClientAction) -> Raised {
    match action {
        pe::ClientAction::ContainerClick(k) => Raised::PlayerContainerClick(PlayerContainerClick {
            player,
            seq,
            window: k.window,
            block: k.block.map(|b| [b.x, b.y, b.z]),
            slot: k.slot,
            button: k.button,
            mode: k.mode,
        }),
        pe::ClientAction::ContainerOpen(b) => Raised::PlayerContainerOpen(PlayerContainerOpen {
            player,
            seq,
            block: [b.x, b.y, b.z],
        }),
        pe::ClientAction::ContainerCraft(c) => Raised::PlayerContainerCraft(PlayerContainerCraft {
            player,
            seq,
            window: c.window,
            block: c.block.map(|b| [b.x, b.y, b.z]),
            item: c.item,
            count: c.count,
            all: c.all,
        }),
        pe::ClientAction::ContainerDrag(d) => Raised::PlayerContainerDrag(PlayerContainerDrag {
            player,
            seq,
            window: d.window,
            block: d.block.map(|b| [b.x, b.y, b.z]),
            slots: d.slots,
        }),
        pe::ClientAction::ContainerClose(c) => Raised::PlayerContainerClose(PlayerContainerClose {
            player,
            seq,
            window: c.window,
            block: [c.block.x, c.block.y, c.block.z],
        }),
        // The caller passes only the screen's actions above.
        _ => Raised::PlayerSwing(PlayerSwing { player, seq }),
    }
}

fn entity(e: pe::CommandEntity) -> Entity {
    let (x, y, z) = e.position;
    Entity {
        uuid: e.uuid,
        kind: e.kind,
        position: [x, y, z],
        player: e.player.map(PlayerHandle::from_wit),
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
        pe::CommandValue::Position((x, y, z)) => Arg::Position([x, y, z]),
        pe::CommandValue::Decimal(d) => Arg::Decimal(d),
        // A tick is 50 milliseconds.
        pe::CommandValue::Duration(t) => Arg::Duration(Duration::from_millis(u64::from(t) * 50)),
        pe::CommandValue::Entities(all) => Arg::Entities(all.into_iter().map(entity).collect()),
        pe::CommandValue::Profile(p) => Arg::Profile(Profile {
            uuid: p.uuid,
            name: p.name,
            player: p.player.map(PlayerHandle::from_wit),
        }),
        pe::CommandValue::Absent => Arg::Absent,
    };
    CommandCall {
        pattern: call.pattern,
        args: call.args.into_iter().map(value).collect(),
    }
}
