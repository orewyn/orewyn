//! The plugin dialog that a client has open (`host:dialogs`,
//! [ADR-0342](../../../../docs/adr/ADR-0342-plugin-dialogs.md)). The edge takes
//! an answer only for the dialog it showed last or one that it leads to, only
//! when every value fits what was asked, and once when the click closes it.

use crate::model::{
    AfterAction, ButtonAction, DIALOG_LINK, Dialog, DialogAnswer, DialogInput, DialogValue,
    InputKind, PlayerCommand,
};
use crate::protocol::generated::play::clientbound::{ClearDialog, ShowDialog};
use crate::protocol::generated::play::serverbound::CustomClickAction;
use crate::protocol::{IdOr, Nbt, NbtCompound, decode_exact, marker};

use crate::edge::error::EdgeError;
use crate::edge::io::Io;

mod definition;

use definition::Definition;

/// The ID of the click action of every button that answers.
const CLICK: &str = "orewyn:dialog";
/// The keys of the additions. A colon is not legal in an input's key.
const SEQ: &str = "orewyn:seq";
const NODE: &str = "orewyn:node";
const BUTTON: &str = "orewyn:button";

/// The dialog that awaits an answer, if any.
#[derive(Debug, Default)]
pub(crate) struct DialogView {
    /// Counts the dialogs shown, so a late answer to an earlier one is dropped.
    seq: i32,
    shown: Option<Dialog>,
    /// The written-out dialogs that a click may show, by their IDs, as encoded NBT.
    inline: Vec<(String, Vec<u8>)>,
}

impl DialogView {
    /// Runs a dialog command of the kernel.
    pub(crate) async fn run(
        &mut self,
        io: &mut Io<marker::Play>,
        command: PlayerCommand,
    ) -> Result<(), EdgeError> {
        // Every other screen ends the written-out one.
        if !matches!(command, PlayerCommand::CloseDialog(Some(_))) {
            self.inline.clear();
        }
        match command {
            PlayerCommand::ShowDialog(dialog) => {
                self.seq = self.seq.wrapping_add(1);
                let definition = Definition {
                    seq: self.seq,
                    tree: dialog.tree(),
                };
                let nbt = definition.dialog(&dialog)?;
                self.shown = Some(*dialog);
                io.send(&ShowDialog {
                    dialog: IdOr::Inline(nbt),
                })
                .await
            }
            PlayerCommand::ShowRegistryDialog(id) => {
                self.shown = None;
                io.send(&ShowDialog {
                    dialog: IdOr::Id(id),
                })
                .await
            }
            PlayerCommand::ShowInlineDialog(dialogs) => {
                self.shown = None;
                self.inline = dialogs;
                match self.inline.first() {
                    Some((_, bytes)) => send(io, bytes).await,
                    None => Ok(()),
                }
            }
            PlayerCommand::CloseDialog(only) => {
                if only.is_some_and(|id| self.shown.as_ref().is_none_or(|d| d.id != id)) {
                    return Ok(());
                }
                self.shown = None;
                self.inline.clear();
                io.send(&ClearDialog {}).await
            }
            _ => Ok(()),
        }
    }

    /// The client's screen is gone, as after a respawn.
    pub(crate) fn forget(&mut self) {
        self.shown = None;
        self.inline.clear();
    }

    /// Shows the dialog that the click asks for, if it is one of those that
    /// the dialog shown last leads to.
    pub(crate) async fn follow(
        &self,
        io: &mut Io<marker::Play>,
        click: &CustomClickAction,
    ) -> Result<(), EdgeError> {
        if click.id.as_str() != DIALOG_LINK {
            return Ok(());
        }
        let asked = click.payload.0.0.as_ref().and_then(Nbt::as_str);
        match self
            .inline
            .iter()
            .find(|(id, _)| Some(id.as_str()) == asked)
        {
            Some((_, bytes)) => send(io, bytes).await,
            None => Ok(()),
        }
    }

    /// The answer in a click, if it is one to the dialog that is shown or to
    /// one that it leads to.
    pub(crate) fn answered(&mut self, click: &CustomClickAction) -> Option<DialogAnswer> {
        if click.id.as_str() != CLICK {
            return None;
        }
        let payload = click.payload.0.0.as_ref()?.as_compound()?;
        if int(payload, SEQ)? != self.seq {
            return None;
        }
        let node = usize::try_from(int(payload, NODE)?).ok()?;
        let dialog = *self.shown.as_ref()?.tree().get(node)?;
        let button = u8::try_from(int(payload, BUTTON)?).ok()?;
        let answers = dialog.buttons().get(usize::from(button))?.action == ButtonAction::Answer;
        if !answers {
            return None;
        }
        let values = dialog
            .inputs
            .iter()
            .map(|i| Some((i.key.clone(), value(i, payload.get(&i.key)?)?)))
            .collect::<Option<Vec<_>>>()?;
        let answer = DialogAnswer {
            dialog: dialog.id.clone(),
            button,
            values,
        };
        // A dialog that the click closes answers once; one that stays, again.
        if dialog.after == AfterAction::Close {
            self.shown = None;
        }
        Some(answer)
    }
}

/// Shows a dialog that the kernel encoded, so it reads back.
async fn send(io: &mut Io<marker::Play>, bytes: &[u8]) -> Result<(), EdgeError> {
    let Ok(nbt) = decode_exact::<Nbt>(bytes) else {
        return Ok(());
    };
    io.send(&ShowDialog {
        dialog: IdOr::Inline(nbt),
    })
    .await
}

fn int(payload: &NbtCompound, key: &str) -> Option<i32> {
    match payload.get(key)? {
        Nbt::Int(v) => Some(*v),
        _ => None,
    }
}

/// The value of one input, if it is what the input asked for.
fn value(input: &DialogInput, sent: &Nbt) -> Option<DialogValue> {
    match (&input.kind, sent) {
        (
            InputKind::Text {
                max_length,
                multiline,
                ..
            },
            Nbt::String(s),
        ) => {
            let lines = match multiline {
                Some(m) => m.max_lines.map_or(usize::MAX, usize::from),
                None => 1,
            };
            // The client counts UTF-16 units.
            (s.encode_utf16().count() <= usize::from(*max_length) && s.split('\n').count() <= lines)
                .then(|| DialogValue::Text(s.clone()))
        }
        (InputKind::Boolean { .. }, Nbt::Byte(b)) => Some(DialogValue::Flag(*b != 0)),
        (InputKind::Choice { options, .. }, Nbt::String(s)) => options
            .iter()
            .any(|(id, _)| id == s)
            .then(|| DialogValue::Text(s.clone())),
        (InputKind::Number { start, end, .. }, Nbt::Float(v)) => (start.min(*end)
            ..=start.max(*end))
            .contains(v)
            .then_some(DialogValue::Number(*v)),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
