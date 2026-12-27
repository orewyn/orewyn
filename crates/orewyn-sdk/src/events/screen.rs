//! What a client did on an inventory screen, from the bindings to the SDK's types.

use super::Raised;
use super::containers::{
    PlayerContainerClose, PlayerContainerCraft, PlayerContainerDrag, PlayerContainerOpen,
};
use super::interaction::{PlayerContainerClick, PlayerSwing};
use crate::handles::PlayerHandle;
use crate::world::orewyn::player::events as pe;

/// A click on, or the end of, an inventory screen.
pub(super) fn raised(player: PlayerHandle, seq: u64, action: pe::ClientAction) -> Raised {
    match action {
        pe::ClientAction::ContainerClick(k) => Raised::PlayerContainerClick(PlayerContainerClick {
            player,
            seq,
            window: k.window,
            block: k.block.map(|b| [b.x, b.y, b.z]).map(Into::into),
            slot: k.slot,
            button: k.button,
            mode: k.mode,
        }),
        pe::ClientAction::ContainerOpen(b) => Raised::PlayerContainerOpen(PlayerContainerOpen {
            player,
            seq,
            block: [b.x, b.y, b.z].into(),
        }),
        pe::ClientAction::ContainerCraft(c) => Raised::PlayerContainerCraft(PlayerContainerCraft {
            player,
            seq,
            window: c.window,
            block: c.block.map(|b| [b.x, b.y, b.z]).map(Into::into),
            item: c.item,
            count: c.count,
            all: c.all,
        }),
        pe::ClientAction::ContainerDrag(d) => Raised::PlayerContainerDrag(PlayerContainerDrag {
            player,
            seq,
            window: d.window,
            block: d.block.map(|b| [b.x, b.y, b.z]).map(Into::into),
            slots: d.slots,
        }),
        pe::ClientAction::ContainerClose(c) => Raised::PlayerContainerClose(PlayerContainerClose {
            player,
            seq,
            window: c.window,
            block: [c.block.x, c.block.y, c.block.z].into(),
        }),
        // The caller passes only the screen's actions above.
        _ => Raised::PlayerSwing(PlayerSwing {
            player,
            seq,
            item: None,
        }),
    }
}
