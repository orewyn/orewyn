//! The host contract `host:menus`: a chest or other vanilla screen with named items,
//! and stations with no block
//! ([ADR 0128](../../../docs/adr/0128-plugin-menus.md)).

use std::collections::BTreeSet;

use crate::kernel::{ClientOp, Sender, Worlds};
use crate::model::{MENU_ROWS, Menu, MenuId, MenuItem, MenuScreen, PlayerCommand, Station};
use crate::plugin::contracts::{ContractError, Handle, Value};

use crate::plugin::host::host_items;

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
        };
        menu.items = items(worlds, list, menu.slots())?;
        Ok::<_, ContractError>(PlayerCommand::OpenMenu(Box::new(menu)))
    };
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
            ClientOp::Show(menu(*number, *rows, None, title, list)?)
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
            ClientOp::Show(menu(*number, 0, Some(screen), title, list)?)
        }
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
