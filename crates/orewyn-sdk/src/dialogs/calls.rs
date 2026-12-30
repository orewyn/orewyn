//! The calls of `host:dialogs/write`.

use alloc::vec::Vec;

use super::button::Action;
use super::input::Kind;
use super::{AfterAction, Body, Dialog, DialogButton, DialogInput, Type};
use crate::ctx::Ctx;
use crate::error::Error;
use crate::handles::PlayerHandle;
use crate::text::Text;
use crate::text::wire::block;
use crate::world::host::dialogs::write;

fn optional(out: &mut Vec<u8>, text: Option<&Text>) {
    block(out, &text.map(Text::to_wire).unwrap_or_default());
}

fn count(out: &mut Vec<u8>, items: usize) -> Result<(), Error> {
    out.push(u8::try_from(items).map_err(|_| Error::new("a dialog has too many parts"))?);
    Ok(())
}

fn input(out: &mut Vec<u8>, input: &DialogInput) -> Result<(), Error> {
    let key = u8::try_from(input.key.len()).map_err(|_| Error::new("a key is too long"))?;
    let kind = match input.kind {
        Kind::Text { .. } => 0,
        Kind::Checkbox(_) => 1,
        Kind::Choice { .. } => 2,
        Kind::Slider(_) => 3,
    };
    out.extend_from_slice(&[kind, key]);
    out.extend_from_slice(input.key.as_bytes());
    block(out, &input.label.to_wire());
    match &input.kind {
        Kind::Text {
            initial,
            max_length,
            multiline,
        } => {
            out.extend_from_slice(&max_length.to_le_bytes());
            block(out, initial.as_bytes());
            out.push(u8::from(multiline.is_some()));
            if let Some((max_lines, height)) = multiline {
                out.push(*max_lines);
                out.extend_from_slice(&height.to_le_bytes());
            }
        }
        Kind::Checkbox(initial) => out.push(u8::from(*initial)),
        Kind::Choice { options, initial } => {
            count(out, options.len())?;
            for (id, shown) in options {
                block(out, id.as_bytes());
                block(out, &shown.to_wire());
            }
            out.push(*initial);
        }
        Kind::Slider(numbers) => {
            for n in numbers {
                out.extend_from_slice(&n.to_le_bytes());
            }
        }
    }
    Ok(())
}

fn body(out: &mut Vec<u8>, part: &Body) -> Result<(), Error> {
    match part {
        Body::Message(line) => {
            out.push(0);
            block(out, &line.to_wire());
        }
        Body::Item {
            item,
            description,
            flags,
        } => {
            out.push(1);
            let mut stack = Vec::new();
            crate::items::pack(&mut stack, 0, Some(item))?;
            block(out, &stack);
            optional(out, description.as_ref());
            out.push(*flags);
        }
    }
    Ok(())
}

/// A dialog inside another: its number, then itself.
fn nested(out: &mut Vec<u8>, number: u32, dialog: &Dialog) -> Result<(), Error> {
    out.extend_from_slice(&number.to_le_bytes());
    definition(out, dialog)
}

fn button(out: &mut Vec<u8>, button: &DialogButton) -> Result<(), Error> {
    block(out, &button.label.to_wire());
    optional(out, button.tooltip.as_ref());
    let (action, text) = match &button.action {
        Action::Answer => (0, None),
        Action::Nothing => (1, None),
        Action::OpenUrl(t) => (2, Some(t)),
        Action::Copy(t) => (3, Some(t)),
        Action::Suggest(t) => (4, Some(t)),
        Action::Run(t) => (5, Some(t)),
        Action::Show(..) => (6, None),
    };
    out.push(action);
    if let Some(text) = text {
        block(out, text.as_bytes());
    }
    if let Action::Show(number, dialog) = &button.action {
        nested(out, *number, dialog)?;
    }
    Ok(())
}

fn exit(out: &mut Vec<u8>, dialog: &Dialog) -> Result<(), Error> {
    out.push(u8::from(dialog.exit.is_some()));
    dialog.exit.iter().try_for_each(|b| button(out, b))
}

fn kind(out: &mut Vec<u8>, dialog: &Dialog) -> Result<(), Error> {
    let buttons = matches!(dialog.kind, Type::Buttons);
    let fixed = matches!(dialog.kind, Type::Notice(_) | Type::Confirmation(_));
    if (!buttons && !dialog.buttons.is_empty()) || (fixed && dialog.exit.is_some()) {
        return Err(Error::new("this type of dialog takes no more buttons"));
    }
    match &dialog.kind {
        Type::Buttons => {
            out.push(0);
            count(out, dialog.buttons.len())?;
            dialog.buttons.iter().try_for_each(|b| button(out, b))?;
            exit(out, dialog)?;
        }
        Type::Notice(ok) => {
            out.push(1);
            button(out, ok)?;
        }
        Type::Confirmation(both) => {
            out.push(2);
            both.iter().try_for_each(|b| button(out, b))?;
        }
        Type::List(dialogs) => {
            out.push(3);
            count(out, dialogs.len())?;
            for (number, listed) in dialogs {
                nested(out, *number, listed)?;
            }
            exit(out, dialog)?;
        }
        Type::ServerLinks => {
            out.push(4);
            exit(out, dialog)?;
        }
    }
    Ok(())
}

fn definition(out: &mut Vec<u8>, dialog: &Dialog) -> Result<(), Error> {
    let after = match dialog.after {
        AfterAction::Close => 0,
        AfterAction::None => 1,
        AfterAction::Wait => 2,
    };
    out.push(u8::from(dialog.escape) | u8::from(dialog.pause) << 1);
    out.push(after);
    block(out, &dialog.title.to_wire());
    optional(out, dialog.external_title.as_ref());
    count(out, dialog.body.len())?;
    dialog.body.iter().try_for_each(|b| body(out, b))?;
    count(out, dialog.inputs.len())?;
    dialog.inputs.iter().try_for_each(|i| input(out, i))?;
    kind(out, dialog)
}

impl Ctx {
    /// Shows a dialog. Each plugin numbers its own dialogs. A player sees
    /// one at a time: the last call wins.
    ///
    /// # Errors
    ///
    /// When the handle is stale, a part is over its limit or does not fit, such
    /// as a key that is used twice.
    pub fn show_dialog(
        &mut self,
        player: PlayerHandle,
        number: u32,
        dialog: &Dialog,
    ) -> Result<(), Error> {
        let mut out = Vec::new();
        definition(&mut out, dialog)?;
        Ok(write::show(player.to_wit(), number, &out)?)
    }

    /// Shows a dialog of a data pack or of vanilla by its ID, such as `acme:welcome`. It also
    /// takes one that is written out, such as `{type:notice,title:"Hi"}`.
    /// The instance hears no answer to it: its buttons do what the file says. A dialog
    /// of a pack can hold the dialogs that it leads to, but not lead back to one of them.
    ///
    /// # Errors
    ///
    /// When the handle is stale, there is no such dialog, or its file cannot be shown. Also
    /// when the written one is wrong, which the message says.
    pub fn show_named_dialog(&mut self, player: PlayerHandle, dialog: &str) -> Result<(), Error> {
        Ok(write::show_named(player.to_wit(), dialog)?)
    }

    /// Closes the dialog with this number, if the player has it open. A dialog
    /// that another leads to closes with the number of the first.
    ///
    /// # Errors
    ///
    /// When the handle is stale.
    pub fn close_dialog(&mut self, player: PlayerHandle, number: u32) -> Result<(), Error> {
        Ok(write::close(player.to_wit(), number)?)
    }

    /// Closes the dialog that the player has open, whoever showed it, as `/dialog clear`
    /// does.
    ///
    /// # Errors
    ///
    /// As [`Ctx::show_dialog`].
    pub fn close_any_dialog(&mut self, player: PlayerHandle) -> Result<(), Error> {
        Ok(write::close_any(player.to_wit())?)
    }
}
