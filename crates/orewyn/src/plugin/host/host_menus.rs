//! The host contract `host:menus`: a chest or other vanilla screen with named items,
//! and stations with no block
//! ([ADR-0099](../../../docs/adr/ADR-0099-plugin-menus.md)).

use std::collections::BTreeSet;

use crate::kernel::{ClientOp, Sender, Worlds};
use crate::model::{
    MENU_ROWS, Menu, MenuId, MenuItem, MenuScreen, OpenSlots, PlayerCommand, Station,
};
use crate::plugin::contracts::{ContractError, Handle, Value};

use crate::plugin::host::host_items;

mod slots;
mod trades;

/// The largest stack that the client draws.
const MAX_COUNT: u8 = 99;

fn failed(e: impl Into<String>) -> ContractError {
    ContractError::Failed(e.into())
}

fn items(worlds: &Worlds, bytes: &[u8], slots: u8) -> Result<Vec<MenuItem>, ContractError> {
    let data = worlds.item_data().map_err(failed)?;
    let mut used = BTreeSet::new();
    host_items::read(&data, bytes, Some(MAX_COUNT))?
        .into_iter()
        .map(|(slot, stack)| {
            if slot >= slots {
                return Err(failed(format!(
                    "slot {slot} is not in a menu of {slots} slots"
                )));
            }
            if !used.insert(slot) {
                return Err(failed(format!("two items in slot {slot}")));
            }
            let stack = stack.ok_or_else(|| failed("a menu item has a count of 1 to 99"))?;
            Ok(MenuItem { slot, stack })
        })
        .collect()
}

/// Answers one call of `host:menus/write`; the player handle is the first
/// argument of every function.
pub(crate) fn call(
    worlds: &Worlds,
    by: &Sender<'_>,
    function: &str,
    player: Handle,
    rest: &[Value],
) -> Result<Value, ContractError> {
    let id = |number| MenuId {
        plugin: by.plugin.to_owned(),
        number,
    };
    let menu = |number, rows, screen, title: &[u8], list: &[u8]| {
        let mut menu = Menu {
            id: id(number),
            rows,
            screen,
            title: host_items::text(&worlds.item_data().map_err(failed)?.table, title)?,
            items: Vec::new(),
            open: OpenSlots::default(),
        };
        menu.items = items(worlds, list, menu.slots())?;
        Ok::<_, ContractError>(menu)
    };
    let open = |menu| PlayerCommand::OpenMenu(Box::new(menu));
    let op = match (function, rest) {
        (
            "open",
            [
                Value::U32(number),
                Value::U8(rows),
                Value::Bytes(title),
                Value::Bytes(list),
            ],
        ) => {
            if !(1..=MENU_ROWS).contains(rows) {
                return Err(failed(format!(
                    "a menu has 1 to {MENU_ROWS} rows, not {rows}"
                )));
            }
            ClientOp::Show(open(menu(*number, *rows, None, title, list)?))
        }
        (
            "open-screen",
            [
                Value::U32(number),
                Value::Str(screen),
                Value::Bytes(title),
                Value::Bytes(list),
            ],
        ) => {
            let screen = MenuScreen::of(screen)
                .ok_or_else(|| failed(format!("no menu screen `{screen}`")))?;
            ClientOp::Show(open(menu(*number, 0, Some(screen), title, list)?))
        }
        (
            "open-with-slots",
            [
                Value::U32(number),
                Value::Str(screen),
                Value::Bytes(title),
                Value::Bytes(list),
                Value::Bytes(open_slots),
            ],
        ) => {
            let (rows, screen) = slots::screen(screen)?;
            let mut shown = menu(*number, rows, screen, title, list)?;
            slots::mark(&mut shown, open_slots)?;
            ClientOp::Show(open(shown))
        }
        ("slot-items", [Value::U32(number)]) => {
            return slots::items_of(worlds, player, &id(*number));
        }
        ("open-trades" | "open-trades-on", arguments) => trades::op(worlds, by.plugin, arguments)?,
        ("close", [Value::U32(number)]) => ClientOp::Show(PlayerCommand::CloseMenu(id(*number))),
        ("open-station", [Value::Str(name)]) => ClientOp::Station(
            Station::of(name).ok_or_else(|| failed(format!("no station `{name}`")))?,
        ),
        (f, _) => {
            return Err(ContractError::BadCall(format!(
                "{f}: the arguments do not match the contract"
            )));
        }
    };
    worlds
        .client_op(by, player, op)
        .map(|()| Value::Unit)
        .map_err(failed)
}
