//! What a client did, from the bindings to the SDK's types. A new client
//! event adds one arm here.

use super::Raised;
use super::chat::PlayerChat;
use super::command::PlayerCommand;
use super::interaction::{
    PlayerContainerClick, PlayerDig, PlayerHeldSlot, PlayerPayload, PlayerSwing, PlayerUseItem,
    PlayerUseOnBlock,
};
use super::player::{PlayerMenuClick, PlayerMenuClosed, PlayerMove, PlayerPong};
use crate::handles::PlayerHandle;
use crate::world::loam::player::events as pe;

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
        pe::ClientAction::Swing => Raised::PlayerSwing(PlayerSwing { player, seq: c.seq }),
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
        | pe::ClientAction::MenuClick(_)
        | pe::ClientAction::MenuClosed(_)) => screen(player, c.seq, a),
        pe::ClientAction::Command(line) => Raised::PlayerCommand(PlayerCommand {
            player,
            seq: c.seq,
            line,
        }),
        pe::ClientAction::Chat(message) => Raised::PlayerChat(PlayerChat {
            player,
            seq: c.seq,
            message,
        }),
    }
}

/// A click on, or the end of, an inventory screen or a menu.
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
        pe::ClientAction::MenuClick(m) => Raised::PlayerMenuClick(PlayerMenuClick {
            player,
            seq,
            plugin: m.plugin,
            menu: m.menu,
            slot: m.slot,
            button: m.button,
            shift: m.shift,
        }),
        pe::ClientAction::MenuClosed(m) => Raised::PlayerMenuClosed(PlayerMenuClosed {
            player,
            seq,
            plugin: m.plugin,
            menu: m.menu,
        }),
        // The caller passes only the three above.
        _ => Raised::PlayerSwing(PlayerSwing { player, seq }),
    }
}
