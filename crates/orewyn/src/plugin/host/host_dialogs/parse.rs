//! A whole dialog of the definition, with the dialogs that it leads to.

use std::collections::BTreeSet;

use crate::model::item::ItemData;
use crate::model::{
    AfterAction, DIALOG_BODY, DIALOG_BUTTONS, DIALOG_DEPTH, DIALOG_INPUTS, DIALOG_NODES, Dialog,
    DialogBody, DialogInput, DialogKind, MenuId,
};
use crate::plugin::contracts::ContractError;
use crate::plugin::host::host_dialogs::reader::{Reader, failed};
use crate::plugin::host::host_items;

/// The largest stack that the client draws.
const MAX_COUNT: u8 = 99;

/// What the dialogs of one definition share.
pub(super) struct Parser<'a> {
    /// The plugin.
    pub(super) plugin: &'a str,
    /// Whether a button may run a command.
    pub(super) commands: bool,
    /// The items there are.
    pub(super) items: &'a ItemData,
    /// The dialogs read so far.
    pub(super) nodes: usize,
    /// The dialogs that hold the one being read.
    pub(super) depth: usize,
}

impl Parser<'_> {
    pub(super) fn dialog(
        &mut self,
        number: u32,
        r: &mut Reader<'_>,
    ) -> Result<Dialog, ContractError> {
        self.nodes += 1;
        self.depth += 1;
        if self.nodes > DIALOG_NODES || self.depth > DIALOG_DEPTH {
            return Err(failed(format!(
                "a dialog holds at most {DIALOG_NODES} dialogs, {DIALOG_DEPTH} deep"
            )));
        }
        let flags = r.byte()?;
        let (escape, pause) = (flags & 1 != 0, flags & 2 != 0);
        let after = match r.byte()? {
            0 => AfterAction::Close,
            1 => AfterAction::None,
            2 => AfterAction::Wait,
            n => return Err(failed(format!("there is no after action {n}"))),
        };
        // Vanilla refuses a dialog that pauses the game and stays open.
        if pause && after == AfterAction::None {
            return Err(failed("a dialog that stays open cannot pause the game"));
        }
        let title = r.text()?;
        let external_title = r.optional_text()?;
        let body = r.list(DIALOG_BODY, "parts of a body", |r| self.body(r))?;
        let inputs = r.list(DIALOG_INPUTS, "inputs", Reader::input)?;
        let mut keys = BTreeSet::new();
        if let Some(twice) = inputs.iter().find(|i| !keys.insert(i.key.as_str())) {
            return Err(failed(format!("two inputs have the key `{}`", twice.key)));
        }
        let kind = self.kind(r, &inputs)?;
        self.depth -= 1;
        Ok(Dialog {
            id: MenuId {
                plugin: self.plugin.to_owned(),
                number,
            },
            title,
            external_title,
            body,
            inputs,
            escape,
            pause,
            after,
            kind,
        })
    }

    /// A dialog inside another: its number, then itself.
    pub(super) fn nested(&mut self, r: &mut Reader<'_>) -> Result<Dialog, ContractError> {
        let number = r.word()?;
        self.dialog(number, r)
    }

    fn kind(
        &mut self,
        r: &mut Reader<'_>,
        inputs: &[DialogInput],
    ) -> Result<DialogKind, ContractError> {
        Ok(match r.byte()? {
            0 => {
                let actions = r.list(DIALOG_BUTTONS, "buttons", |r| self.button(r, inputs))?;
                if actions.is_empty() {
                    return Err(failed("a dialog needs a button"));
                }
                let exit = self.optional_button(r, inputs)?;
                DialogKind::MultiAction { actions, exit }
            }
            1 => DialogKind::Notice(self.button(r, inputs)?),
            2 => DialogKind::Confirmation {
                yes: self.button(r, inputs)?,
                no: self.button(r, inputs)?,
            },
            3 => {
                let dialogs = r.list(DIALOG_NODES, "dialogs", |r| self.nested(r))?;
                if dialogs.is_empty() {
                    return Err(failed("a dialog list needs a dialog"));
                }
                let exit = self.optional_button(r, inputs)?;
                DialogKind::List { dialogs, exit }
            }
            4 => DialogKind::ServerLinks {
                exit: self.optional_button(r, inputs)?,
            },
            n => return Err(failed(format!("there is no dialog of type {n}"))),
        })
    }

    fn body(&mut self, r: &mut Reader<'_>) -> Result<DialogBody, ContractError> {
        match r.byte()? {
            0 => Ok(DialogBody::Message(r.text()?)),
            1 => {
                let packed = r.block()?;
                let stack = host_items::read(self.items, packed, Some(MAX_COUNT))?
                    .pop()
                    .and_then(|(_, stack)| stack)
                    .ok_or_else(|| failed("an item of a body has a count of 1 to 99"))?;
                let description = r.optional_text()?;
                let flags = r.byte()?;
                Ok(DialogBody::Item {
                    stack,
                    description,
                    decorations: flags & 1 != 0,
                    tooltip: flags & 2 != 0,
                })
            }
            n => Err(failed(format!("there is no body of kind {n}"))),
        }
    }
}
