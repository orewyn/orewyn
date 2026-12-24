//! The calls of `host:dialogs/write`.

use alloc::vec::Vec;

use super::{Dialog, DialogInput, Kind};
use crate::ctx::Ctx;
use crate::error::Error;
use crate::handles::PlayerHandle;
use crate::text::Text;
use crate::world::host::dialogs::write;

/// Bytes with their four-byte length.
fn block(out: &mut Vec<u8>, bytes: &[u8]) {
    out.extend_from_slice(&u32::try_from(bytes.len()).unwrap_or(u32::MAX).to_le_bytes());
    out.extend_from_slice(bytes);
}

fn pack(out: &mut Vec<u8>, input: &DialogInput) -> Result<(), Error> {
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
        } => {
            out.extend_from_slice(&max_length.to_le_bytes());
            block(out, initial.as_bytes());
        }
        Kind::Checkbox(initial) => out.push(u8::from(*initial)),
        Kind::Choice { options, initial } => {
            out.push(u8::try_from(options.len()).map_err(|_| Error::new("too many options"))?);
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

impl Ctx {
    /// Shows a dialog; each plugin numbers its own dialogs. A player sees
    /// one at a time: the last call wins.
    ///
    /// # Errors
    ///
    /// When the handle is stale, the dialog has no button, or a part is
    /// over its limit or does not fit, such as a key that is used twice.
    pub fn show_dialog(
        &mut self,
        player: PlayerHandle,
        number: u32,
        dialog: &Dialog,
    ) -> Result<(), Error> {
        let mut body = Vec::new();
        for line in &dialog.body {
            block(&mut body, &line.to_wire());
        }
        let mut inputs = Vec::new();
        for input in &dialog.inputs {
            pack(&mut inputs, input)?;
        }
        let mut buttons = Vec::new();
        for (label, tooltip) in &dialog.buttons {
            block(&mut buttons, &label.to_wire());
            let tooltip = tooltip.as_ref().map(Text::to_wire).unwrap_or_default();
            block(&mut buttons, &tooltip);
        }
        let title = dialog.title.to_wire();
        Ok(write::show(
            player.to_wit(),
            number,
            &title,
            &body,
            &inputs,
            &buttons,
        )?)
    }

    /// Closes the dialog with this number, if the player has it open.
    ///
    /// # Errors
    ///
    /// When the handle is stale.
    pub fn close_dialog(&mut self, player: PlayerHandle, number: u32) -> Result<(), Error> {
        Ok(write::close(player.to_wit(), number)?)
    }
}
