//! The host contract `host:menus`: a chest screen with named items
//! ([ADR 0128](../../../docs/adr/0128-plugin-menus.md)).

use std::collections::BTreeSet;

use crate::kernel::{ClientOp, Sender, Worlds};
use crate::model::{MENU_ROWS, Menu, MenuId, MenuItem, PlayerCommand, Text};
use crate::plugin::contracts::{ContractError, Handle, Value};

/// The largest stack that the client draws.
const MAX_COUNT: u8 = 99;

/// The most lore lines of one item.
const MAX_LORE: u8 = 32;

fn failed(e: impl Into<String>) -> ContractError {
    ContractError::Failed(e.into())
}

/// Reads the packed items of `menus.wit`.
struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], ContractError> {
        let (head, rest) = self
            .0
            .split_at_checked(n)
            .ok_or_else(|| failed("the items are cut short"))?;
        self.0 = rest;
        Ok(head)
    }

    fn byte(&mut self) -> Result<u8, ContractError> {
        Ok(self.take(1)?[0])
    }

    /// Bytes with a four-byte length.
    fn block(&mut self) -> Result<&'a [u8], ContractError> {
        let mut len = [0; 4];
        len.copy_from_slice(self.take(4)?);
        self.take(usize::try_from(u32::from_le_bytes(len)).unwrap_or(usize::MAX))
    }

    fn text(&mut self) -> Result<Text, ContractError> {
        Text::from_wire(self.block()?).map_err(failed)
    }

    fn item(&mut self, worlds: &Worlds, slots: u8) -> Result<MenuItem, ContractError> {
        let slot = self.byte()?;
        if slot >= slots {
            return Err(failed(format!(
                "slot {slot} is not in a menu of {slots} slots"
            )));
        }
        let count = self.byte()?;
        if !(1..=MAX_COUNT).contains(&count) {
            return Err(failed(format!(
                "an item has a count of 1 to {MAX_COUNT}, not {count}"
            )));
        }
        let len = self.byte()?;
        let name = core::str::from_utf8(self.take(len.into())?)
            .map_err(|_| failed("an item name is not UTF-8"))?;
        let item = worlds.item_id(name).map_err(failed)?;
        let shown = self.block()?;
        let shown = (!shown.is_empty())
            .then(|| Text::from_wire(shown).map_err(failed))
            .transpose()?;
        let lines = self.byte()?;
        if lines > MAX_LORE {
            return Err(failed(format!("an item has at most {MAX_LORE} lore lines")));
        }
        let lore = (0..lines).map(|_| self.text()).collect::<Result<_, _>>()?;
        Ok(MenuItem {
            slot,
            count,
            item,
            name: shown,
            lore,
        })
    }
}

fn items(worlds: &Worlds, bytes: &[u8], rows: u8) -> Result<Vec<MenuItem>, ContractError> {
    let mut reader = Reader(bytes);
    let mut out = Vec::new();
    let mut used = BTreeSet::new();
    while !reader.0.is_empty() {
        let item = reader.item(worlds, rows * 9)?;
        if !used.insert(item.slot) {
            return Err(failed(format!("two items in slot {}", item.slot)));
        }
        out.push(item);
    }
    Ok(out)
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
                title: Text::from_wire(title).map_err(failed)?,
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
