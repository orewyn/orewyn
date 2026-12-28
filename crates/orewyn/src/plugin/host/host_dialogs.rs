//! The host contract `host:dialogs`: vanilla's dialog screens
//! ([ADR-0342](../../../docs/adr/ADR-0342-plugin-dialogs.md)).

use crate::kernel::{ClientOp, Sender, Worlds};
use crate::model::{DIALOG_BYTES, Dialog, MenuId, PlayerCommand};
use crate::plugin::contracts::{ContractError, Handle, Value};

mod buttons;
mod inputs;
mod named;
mod parse;
mod reader;
mod screens;

use parse::Parser;
use reader::{Reader, failed};

fn dialog(
    worlds: &Worlds,
    plugin: &str,
    number: u32,
    definition: &[u8],
) -> Result<Dialog, ContractError> {
    if definition.len() > DIALOG_BYTES {
        return Err(failed(format!("a dialog has at most {DIALOG_BYTES} bytes")));
    }
    let items = worlds.item_data().map_err(failed)?;
    let mut parser = Parser {
        plugin,
        items: &items,
        nodes: 0,
        depth: 0,
    };
    let mut reader = Reader(definition, &items.table);
    let dialog = parser.dialog(number, &mut reader)?;
    if !reader.0.is_empty() {
        return Err(failed("the dialog has bytes after its end"));
    }
    Ok(dialog)
}

/// Answers one call of `host:dialogs/write`; the player handle is the first
/// argument of every function.
pub(crate) fn call(
    worlds: &Worlds,
    by: &Sender<'_>,
    function: &str,
    player: Handle,
    rest: &[Value],
) -> Result<Value, ContractError> {
    let op = match (function, rest) {
        ("show", [Value::U32(number), Value::Bytes(definition)]) => {
            let shown = dialog(worlds, by.plugin, *number, definition)?;
            ClientOp::Show(PlayerCommand::ShowDialog(Box::new(shown)))
        }
        ("show-named", [Value::Str(name)]) => ClientOp::Show(named::command(worlds, name)?),
        ("close", [Value::U32(number)]) => {
            ClientOp::Show(PlayerCommand::CloseDialog(Some(MenuId {
                plugin: by.plugin.to_owned(),
                number: *number,
            })))
        }
        ("open-book", [Value::Bytes(pages)]) => {
            ClientOp::Book(screens::pages(worlds, by.plugin, pages)?)
        }
        ("open-sign-editor", [Value::U32(number), Value::Bytes(lines)]) => ClientOp::SignEditor {
            plugin: by.plugin.to_owned(),
            number: *number,
            lines: Box::new(screens::lines(lines)?),
        },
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

/// A call that shows a player a screen: a menu or a dialog.
pub(crate) fn screen(
    worlds: &Worlds,
    by: &Sender<'_>,
    contract: &str,
    function: &str,
    player: Handle,
    rest: &[Value],
) -> Result<Value, ContractError> {
    if contract == "host:dialogs/write" {
        call(worlds, by, function, player, rest)
    } else {
        crate::plugin::host::host_menus::call(worlds, by, function, player, rest)
    }
}
