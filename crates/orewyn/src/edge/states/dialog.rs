//! The plugin dialog that a client has open (`host:dialogs`,
//! [ADR i0443](../../../../docs/adr/i0443-plugin-dialogs.md)). The edge takes
//! an answer only for the dialog it showed last, once, and only when every value
//! fits what was asked.

use crate::model::{
    Dialog, DialogAnswer, DialogInput, DialogValue, InputKind, PlayerCommand, Text,
};
use crate::protocol::generated::play::clientbound::{ClearDialog, ShowDialog};
use crate::protocol::generated::play::serverbound::CustomClickAction;
use crate::protocol::{IdOr, Nbt, NbtCompound, NbtList, marker};

use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::states::world::component;

/// The ID of the click action of every button.
const CLICK: &str = "orewyn:dialog";
/// The keys of the additions. A colon is not legal in an input's key.
const SEQ: &str = "orewyn:seq";
const BUTTON: &str = "orewyn:button";

/// The dialog that awaits an answer, if any.
#[derive(Debug, Default)]
pub(crate) struct DialogView {
    /// Counts the dialogs shown, so a late answer to an earlier one is dropped.
    seq: i32,
    shown: Option<Dialog>,
}

impl DialogView {
    /// Runs a dialog command of the kernel.
    pub(crate) async fn run(
        &mut self,
        io: &mut Io<marker::Play>,
        command: PlayerCommand,
    ) -> Result<(), EdgeError> {
        match command {
            PlayerCommand::ShowDialog(dialog) => {
                self.seq = self.seq.wrapping_add(1);
                let nbt = definition(&dialog, self.seq)?;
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
            PlayerCommand::CloseDialog(only) => {
                if only.is_some_and(|id| self.shown.as_ref().is_none_or(|d| d.id != id)) {
                    return Ok(());
                }
                self.shown = None;
                io.send(&ClearDialog {}).await
            }
            _ => Ok(()),
        }
    }

    /// The client's screen is gone, as after a respawn.
    pub(crate) fn forget(&mut self) {
        self.shown = None;
    }

    /// The answer in a click, if it is one to the dialog that is shown.
    pub(crate) fn answered(&mut self, click: &CustomClickAction) -> Option<DialogAnswer> {
        if click.id.as_str() != CLICK {
            return None;
        }
        let payload = click.payload.0.0.as_ref()?.as_compound()?;
        let dialog = self.shown.as_ref()?;
        if int(payload, SEQ)? != self.seq {
            return None;
        }
        let button = u8::try_from(int(payload, BUTTON)?).ok()?;
        if usize::from(button) >= dialog.buttons.len() {
            return None;
        }
        let values = dialog
            .inputs
            .iter()
            .map(|i| Some((i.key.clone(), value(i, payload.get(&i.key)?)?)))
            .collect::<Option<Vec<_>>>()?;
        // The client closes the dialog on a click, so it answers once.
        self.shown.take().map(|d| DialogAnswer {
            dialog: d.id,
            button,
            values,
        })
    }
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
        (InputKind::Text { max_length, .. }, Nbt::String(s)) => {
            // The client counts UTF-16 units.
            (s.encode_utf16().count() <= usize::from(*max_length))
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

fn text(t: &Text) -> Result<Nbt, EdgeError> {
    Ok(component(t)?.as_nbt().clone())
}

fn string(s: &str) -> Nbt {
    Nbt::String(s.to_owned())
}

fn list(items: Vec<NbtCompound>) -> Result<Nbt, EdgeError> {
    NbtList::new(items.into_iter().map(Nbt::Compound).collect())
        .map(Nbt::List)
        .map_err(|e| EdgeError::Setup(e.to_string()))
}

/// The dialog as vanilla's `multi_action` dialog.
fn definition(dialog: &Dialog, seq: i32) -> Result<Nbt, EdgeError> {
    let body = dialog
        .body
        .iter()
        .map(|line| {
            Ok(NbtCompound::new()
                .with("type", string("minecraft:plain_message"))
                .with("contents", text(line)?))
        })
        .collect::<Result<Vec<_>, EdgeError>>()?;
    let inputs = dialog
        .inputs
        .iter()
        .map(input)
        .collect::<Result<Vec<_>, _>>()?;
    let actions = (0..)
        .zip(&dialog.buttons)
        .map(|(n, button)| {
            let additions = NbtCompound::new()
                .with(SEQ, Nbt::Int(seq))
                .with(BUTTON, Nbt::Int(n));
            let action = NbtCompound::new()
                .with("type", string("minecraft:dynamic/custom"))
                .with("id", string(CLICK))
                .with("additions", Nbt::Compound(additions));
            let mut out = NbtCompound::new()
                .with("label", text(&button.label)?)
                .with("action", Nbt::Compound(action));
            if let Some(tooltip) = &button.tooltip {
                out.insert("tooltip", text(tooltip)?);
            }
            Ok(out)
        })
        .collect::<Result<Vec<_>, EdgeError>>()?;
    let mut out = NbtCompound::new()
        .with("type", string("minecraft:multi_action"))
        .with("title", text(&dialog.title)?)
        .with("actions", list(actions)?);
    if !body.is_empty() {
        out.insert("body", list(body)?);
    }
    if !inputs.is_empty() {
        out.insert("inputs", list(inputs)?);
    }
    Ok(Nbt::Compound(out))
}

fn input(input: &DialogInput) -> Result<NbtCompound, EdgeError> {
    let out = NbtCompound::new()
        .with("key", string(&input.key))
        .with("label", text(&input.label)?);
    Ok(match &input.kind {
        InputKind::Text {
            initial,
            max_length,
        } => out
            .with("type", string("minecraft:text"))
            .with("initial", string(initial))
            .with("max_length", Nbt::Int((*max_length).into())),
        InputKind::Boolean { initial } => out
            .with("type", string("minecraft:boolean"))
            .with("initial", Nbt::Byte((*initial).into())),
        InputKind::Choice { options, initial } => {
            let options = options
                .iter()
                .enumerate()
                .map(|(n, (id, shown))| {
                    Ok(NbtCompound::new()
                        .with("id", string(id))
                        .with("display", text(shown)?)
                        .with("initial", Nbt::Byte((n == *initial).into())))
                })
                .collect::<Result<Vec<_>, EdgeError>>()?;
            out.with("type", string("minecraft:single_option"))
                .with("options", list(options)?)
        }
        InputKind::Number {
            start,
            end,
            step,
            initial,
        } => {
            let mut out = out
                .with("type", string("minecraft:number_range"))
                .with("start", Nbt::Float(*start))
                .with("end", Nbt::Float(*end))
                .with("initial", Nbt::Float(*initial));
            if let Some(step) = step {
                out.insert("step", Nbt::Float(*step));
            }
            out
        }
    })
}

#[cfg(test)]
mod tests;
