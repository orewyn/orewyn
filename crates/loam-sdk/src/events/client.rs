//! What a client did, from the bindings to the SDK's types. A new client
//! event adds one arm here.

use super::Raised;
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
        pe::ClientAction::MenuClick(m) => Raised::PlayerMenuClick(PlayerMenuClick {
            player,
            seq: c.seq,
            plugin: m.plugin,
            menu: m.menu,
            slot: m.slot,
            button: m.button,
            shift: m.shift,
        }),
        pe::ClientAction::MenuClosed(m) => Raised::PlayerMenuClosed(PlayerMenuClosed {
            player,
            seq: c.seq,
            plugin: m.plugin,
            menu: m.menu,
        }),
    }
}
