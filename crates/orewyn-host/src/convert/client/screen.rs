//! The events of container screens.

use crate::model::ClientAction;
use crate::model::item::ClickMode;

use super::{block, click_mode};
use crate::plugin::host::bindings::orewyn::player::events as pe;

/// The events that the kernel raises for container screens.
pub(super) fn screen(action: &ClientAction) -> pe::ClientAction {
    match action {
        ClientAction::ContainerClick(c) => pe::ClientAction::ContainerClick(pe::ContainerClick {
            window: c.window,
            block: c.block.map(block),
            slot: c.slot,
            button: c.button,
            mode: click_mode(c.mode),
        }),
        ClientAction::ContainerOpen(at) => pe::ClientAction::ContainerOpen(block(*at)),
        // A click in the recipe book is a click that fills the first input slot.
        ClientAction::PlaceRecipe(p) => pe::ClientAction::ContainerClick(pe::ContainerClick {
            window: p.window,
            block: p.block.map(block),
            slot: p.slot,
            button: 0,
            mode: click_mode(ClickMode::Pickup),
        }),
        ClientAction::ContainerCraft(c) => pe::ClientAction::ContainerCraft(pe::ContainerCraft {
            window: c.click.window,
            block: c.click.block.map(block),
            item: c.item.clone(),
            count: c.count,
            all: c.click.mode == ClickMode::QuickMove,
        }),
        ClientAction::ContainerDrag(d) => pe::ClientAction::ContainerDrag(pe::ContainerDrag {
            window: d.click.window,
            block: d.click.block.map(block),
            slots: d.slots.clone(),
        }),
        ClientAction::ContainerClose(c) => pe::ClientAction::ContainerClose(pe::OpenedContainer {
            window: c.window,
            block: block(c.block),
        }),
        // The caller passes only the four above.
        _ => pe::ClientAction::Pong(0),
    }
}
