//! The host contract `host:menus`: a chest screen with named items
//! ([ADR 0128](../../../docs/adr/0128-plugin-menus.md)).

use std::collections::BTreeSet;

use crate::kernel::{ClientOp, Sender, Worlds};
use crate::model::{MENU_ROWS, Menu, MenuId, MenuItem, PlayerCommand};
use crate::plugin::contracts::{ContractError, Handle, Value};

use crate::plugin::host::host_items;

/// The largest stack that the client draws.
const MAX_COUNT: u8 = 99;

fn failed(e: impl Into<String>) -> ContractError {
    ContractError::Failed(e.into())
}

fn items(worlds: &Worlds, bytes: &[u8], rows: u8) -> Result<Vec<MenuItem>, ContractError> {
    let data = worlds.item_data().map_err(failed)?;
    let slots = rows * 9;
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
    let command = match (function, rest) {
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
            PlayerCommand::OpenMenu(Box::new(Menu {
                id: id(*number),
                rows: *rows,
                title: host_items::text(&worlds.item_data().map_err(failed)?.table, title)?,
                items: items(worlds, list, *rows)?,
            }))
        }
        ("close", [Value::U32(number)]) => PlayerCommand::CloseMenu(id(*number)),
        (f, _) => {
            return Err(ContractError::BadCall(format!(
                "{f}: the arguments do not match the contract"
            )));
        }
    };
    worlds
        .client_op(by, player, ClientOp::Show(command))
        .map(|()| Value::Unit)
        .map_err(failed)
}
