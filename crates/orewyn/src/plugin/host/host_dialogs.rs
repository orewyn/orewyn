//! The host contract `host:dialogs`: vanilla's form screen
//! ([ADR i0443](../../../docs/adr/i0443-plugin-dialogs.md)).

use std::collections::BTreeSet;

use crate::kernel::{ClientOp, Sender, Worlds};
use crate::model::item::ItemTable;
use crate::model::{
    DIALOG_BODY, DIALOG_BUTTONS, DIALOG_INPUTS, DIALOG_KEY, DIALOG_OPTIONS, DIALOG_TEXT, Dialog,
    DialogButton, DialogInput, InputKind, MenuId, PlayerCommand, Text,
};
use crate::plugin::contracts::{ContractError, Handle, Value};
use crate::plugin::host::host_items::text;

fn failed(e: impl Into<String>) -> ContractError {
    ContractError::Failed(e.into())
}

/// Reads the packed lists of `dialogs.wit`.
struct Reader<'a>(&'a [u8], &'a ItemTable);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], ContractError> {
        let (head, rest) = self
            .0
            .split_at_checked(n)
            .ok_or_else(|| failed("the dialog is cut short"))?;
        self.0 = rest;
        Ok(head)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], ContractError> {
        let mut out = [0; N];
        out.copy_from_slice(self.take(N)?);
        Ok(out)
    }

    fn byte(&mut self) -> Result<u8, ContractError> {
        Ok(self.array::<1>()?[0])
    }

    fn number(&mut self) -> Result<f32, ContractError> {
        let n = f32::from_le_bytes(self.array()?);
        n.is_finite()
            .then_some(n)
            .ok_or_else(|| failed("a number of a slider is not finite"))
    }

    /// Bytes with a four-byte length.
    fn block(&mut self) -> Result<&'a [u8], ContractError> {
        let len = u32::from_le_bytes(self.array()?);
        self.take(usize::try_from(len).unwrap_or(usize::MAX))
    }

    fn string(&mut self) -> Result<String, ContractError> {
        String::from_utf8(self.block()?.to_vec()).map_err(|_| failed("a string is not UTF-8"))
    }

    fn text(&mut self) -> Result<Text, ContractError> {
        let bytes = self.block()?;
        text(self.1, bytes)
    }

    /// Reads items to the end, at most `max` of them.
    fn all<T>(
        mut self,
        max: usize,
        what: &str,
        mut one: impl FnMut(&mut Self) -> Result<T, ContractError>,
    ) -> Result<Vec<T>, ContractError> {
        let mut out = Vec::new();
        while !self.0.is_empty() {
            if out.len() == max {
                return Err(failed(format!("a dialog has at most {max} {what}")));
            }
            out.push(one(&mut self)?);
        }
        Ok(out)
    }

    fn options(&mut self) -> Result<InputKind, ContractError> {
        let count = usize::from(self.byte()?);
        if !(1..=DIALOG_OPTIONS).contains(&count) {
            return Err(failed(format!(
                "a choice has 1 to {DIALOG_OPTIONS} options"
            )));
        }
        let mut used = BTreeSet::new();
        let mut options = Vec::new();
        for _ in 0..count {
            let id = self.string()?;
            if id.is_empty() || id.len() > DIALOG_KEY || !used.insert(id.clone()) {
                return Err(failed(format!("`{id}` is no ID of an option")));
            }
            options.push((id, self.text()?));
        }
        let initial = usize::from(self.byte()?);
        if initial >= count {
            return Err(failed("the initial option is not one of the options"));
        }
        Ok(InputKind::Choice { options, initial })
    }

    fn text_field(&mut self) -> Result<InputKind, ContractError> {
        let max_length = u16::from_le_bytes(self.array()?);
        if !(1..=DIALOG_TEXT).contains(&max_length) {
            return Err(failed(format!(
                "a text input takes 1 to {DIALOG_TEXT} characters"
            )));
        }
        let initial = self.string()?;
        if initial.encode_utf16().count() > usize::from(max_length) {
            return Err(failed("the initial text is longer than the input takes"));
        }
        Ok(InputKind::Text {
            initial,
            max_length,
        })
    }

    fn slider(&mut self) -> Result<InputKind, ContractError> {
        let (start, end) = (self.number()?, self.number()?);
        let (step, initial) = (self.number()?, self.number()?);
        if start >= end || step < 0.0 || !(start..=end).contains(&initial) {
            return Err(failed(
                "a slider needs start below end, a step of 0 or more and its initial value between",
            ));
        }
        Ok(InputKind::Number {
            start,
            end,
            step: (step > 0.0).then_some(step),
            initial,
        })
    }

    fn input(&mut self) -> Result<DialogInput, ContractError> {
        let kind = self.byte()?;
        let len = usize::from(self.byte()?);
        let key = self.take(len)?;
        let legal = |b: &u8| b.is_ascii_alphanumeric() || *b == b'_';
        if !(1..=DIALOG_KEY).contains(&len) || !key.iter().all(legal) {
            return Err(failed(format!(
                "a key is 1 to {DIALOG_KEY} ASCII letters, digits or `_`"
            )));
        }
        let key = String::from_utf8_lossy(key).into_owned();
        let label = self.text()?;
        let kind = match kind {
            0 => self.text_field()?,
            1 => InputKind::Boolean {
                initial: self.byte()? != 0,
            },
            2 => self.options()?,
            3 => self.slider()?,
            n => return Err(failed(format!("there is no input of kind {n}"))),
        };
        Ok(DialogInput { key, label, kind })
    }

    fn button(&mut self) -> Result<DialogButton, ContractError> {
        let label = self.text()?;
        let tooltip = self.block()?;
        let tooltip = (!tooltip.is_empty())
            .then(|| text(self.1, tooltip))
            .transpose()?;
        Ok(DialogButton { label, tooltip })
    }
}

fn dialog(
    items: &ItemTable,
    id: MenuId,
    [title, body, inputs, buttons]: [&[u8]; 4],
) -> Result<Dialog, ContractError> {
    let inputs = Reader(inputs, items).all(DIALOG_INPUTS, "inputs", Reader::input)?;
    let mut keys = BTreeSet::new();
    if let Some(twice) = inputs.iter().find(|i| !keys.insert(i.key.as_str())) {
        return Err(failed(format!("two inputs have the key `{}`", twice.key)));
    }
    let buttons = Reader(buttons, items).all(DIALOG_BUTTONS, "buttons", Reader::button)?;
    if buttons.is_empty() {
        return Err(failed("a dialog needs a button"));
    }
    Ok(Dialog {
        id,
        title: text(items, title)?,
        body: Reader(body, items).all(DIALOG_BODY, "lines", Reader::text)?,
        inputs,
        buttons,
    })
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
    let id = |number| MenuId {
        plugin: by.plugin.to_owned(),
        number,
    };
    let command = match (function, rest) {
        (
            "show",
            [
                Value::U32(number),
                Value::Bytes(title),
                Value::Bytes(body),
                Value::Bytes(inputs),
                Value::Bytes(buttons),
            ],
        ) => PlayerCommand::ShowDialog(Box::new(dialog(
            &worlds.item_data().unwrap_or_default().table,
            id(*number),
            [title, body, inputs, buttons],
        )?)),
        ("close", [Value::U32(number)]) => PlayerCommand::CloseDialog(Some(id(*number))),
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
