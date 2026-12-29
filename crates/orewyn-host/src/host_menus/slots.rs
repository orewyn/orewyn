//! The slots of a menu that a player may fill and empty
//! ([ADR-0444](../../../../../docs/adr/ADR-0444-open-menu-slots.md)).

use crate::kernel::Worlds;
use crate::model::{MENU_ROWS, Menu, MenuId, MenuScreen};
use crate::plugin::contracts::{ContractError, Handle, Value};
use crate::plugin::host::host_items;

use super::failed;

/// The rows and the screen of a registry name: a chest of `rows`, or another screen with 0.
pub(super) fn screen(name: &str) -> Result<(u8, Option<MenuScreen>), ContractError> {
    let rows = name
        .strip_prefix("generic_9x")
        .and_then(|rows| rows.parse().ok())
        .filter(|rows| (1..=MENU_ROWS).contains(rows));
    match rows {
        Some(rows) => Ok((rows, None)),
        None => MenuScreen::of(name)
            .map(|screen| (0, Some(screen)))
            .ok_or_else(|| failed(format!("no menu screen `{name}`"))),
    }
}

/// Opens the slots `open` of the menu, which must be in it and hold no item.
pub(super) fn mark(menu: &mut Menu, open: &[u8]) -> Result<(), ContractError> {
    // An anvil shows a text field, which only the edge's menus read.
    if menu.screen == Some(MenuScreen::Anvil) && !open.is_empty() {
        return Err(failed("an anvil menu has no open slots"));
    }
    let slots = menu.slots();
    for &slot in open {
        if slot >= slots {
            return Err(failed(format!(
                "open slot {slot} is not in a menu of {slots} slots"
            )));
        }
        if menu.items.iter().any(|item| item.slot == slot) {
            return Err(failed(format!("an item in open slot {slot}")));
        }
        menu.open.insert(slot);
    }
    Ok(())
}

/// What the player put into the menu, packed.
pub(super) fn items_of(
    worlds: &Worlds,
    player: Handle,
    menu: &MenuId,
) -> Result<Value, ContractError> {
    let held = worlds.menu_slots(player, menu).map_err(failed)?;
    let mut out = Vec::new();
    host_items::pack(&mut out, held.iter().map(|(slot, stack)| (*slot, stack)));
    Ok(Value::Bytes(out))
}
