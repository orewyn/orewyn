//! The buttons of a dialog and what they do. An action that the client does for
//! the player is checked here, so the client never gets one that it refuses
//! ([ADR i0561](../../../../../../docs/adr/i0561-every-kind-of-dialog.md)).

use crate::model::{
    ButtonAction, DIALOG_COMMAND, DIALOG_COPY, DIALOG_URL, DialogButton, DialogInput,
};
use crate::plugin::contracts::ContractError;
use crate::plugin::host::host_dialogs::parse::Parser;
use crate::plugin::host::host_dialogs::reader::{Reader, failed};

/// The permission that a plugin asks for to let a button run a command.
pub(super) const COMMANDS: &str = "host:dialogs/commands";

fn limited(text: String, max: usize, what: &str) -> Result<String, ContractError> {
    if text.is_empty() || text.encode_utf16().count() > max {
        return Err(failed(format!("{what} has 1 to {max} characters")));
    }
    Ok(text)
}

/// A command or chat text: one line without control characters.
fn line(text: String, what: &str) -> Result<String, ContractError> {
    if text.chars().any(|c| c.is_control() || c == '§') {
        return Err(failed(format!(
            "{what} holds a character that chat refuses"
        )));
    }
    limited(text, DIALOG_COMMAND, what)
}

fn url(text: String) -> Result<String, ContractError> {
    let web = ["https://", "http://"].iter().any(|s| text.starts_with(s));
    if !web || text.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(failed("a button opens an `http` or `https` address"));
    }
    limited(text, DIALOG_URL, "an address")
}

/// Checks that every `$(key)` of a command names an input: the client refuses
/// a dialog with a template that it cannot read.
fn template(command: &str, inputs: &[DialogInput]) -> Result<(), ContractError> {
    for part in command.split("$(").skip(1) {
        let key = part.split_once(')').map(|(key, _)| key);
        if !key.is_some_and(|k| inputs.iter().any(|i| i.key == k)) {
            return Err(failed(format!("`{command}` names no input after `$(`")));
        }
    }
    Ok(())
}

impl Parser<'_> {
    pub(super) fn button(
        &mut self,
        r: &mut Reader<'_>,
        inputs: &[DialogInput],
    ) -> Result<DialogButton, ContractError> {
        let label = r.text()?;
        let tooltip = r.optional_text()?;
        let action = match r.byte()? {
            0 => ButtonAction::Answer,
            1 => ButtonAction::Nothing,
            2 => ButtonAction::OpenUrl(url(r.string()?)?),
            3 => ButtonAction::Copy(limited(r.string()?, DIALOG_COPY, "a copied text")?),
            4 => ButtonAction::Suggest(line(r.string()?, "a suggested command")?),
            5 => ButtonAction::Run(self.command(line(r.string()?, "a command")?, inputs)?),
            6 => ButtonAction::Show(Box::new(self.nested(r)?)),
            n => return Err(failed(format!("there is no button action of kind {n}"))),
        };
        Ok(DialogButton {
            label,
            tooltip,
            action,
        })
    }

    fn command(&self, command: String, inputs: &[DialogInput]) -> Result<String, ContractError> {
        if !self.commands {
            return Err(failed(format!(
                "a button that runs a command needs the permission `{COMMANDS}`"
            )));
        }
        template(&command, inputs)?;
        Ok(command)
    }

    /// A button that may be left out.
    pub(super) fn optional_button(
        &mut self,
        r: &mut Reader<'_>,
        inputs: &[DialogInput],
    ) -> Result<Option<DialogButton>, ContractError> {
        r.flag()?.then(|| self.button(r, inputs)).transpose()
    }
}
