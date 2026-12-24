//! Dialogs: vanilla's form screen with text, inputs and buttons
//! (`host:dialogs/write`). A click on a button raises
//! `orewyn:player/dialog-answer`. Each call applies after this tick's calls.
//!
//! ```
//! use orewyn::prelude::*;
//!
//! fn ask(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
//!     let form = Dialog::new(text!("Join the game"))
//!         .body(Text::plain("Pick a team."))
//!         .input(DialogInput::text("nick", text!("Nickname"), 16))
//!         .input(DialogInput::choice("team", text!("Team"), [("red", text!("Red"))]))
//!         .button(text!("Play"));
//!     ctx.show_dialog(player, 1, &form)
//! }
//! # let _ = ask;
//! ```

use alloc::string::String;
use alloc::vec::Vec;

use crate::text::Text;

#[derive(Debug, Clone, PartialEq)]
enum Kind {
    Text {
        initial: String,
        max_length: u16,
    },
    Checkbox(bool),
    Choice {
        options: Vec<(String, Text)>,
        initial: u8,
    },
    /// Start, end, step and initial value.
    Slider([f32; 4]),
}

/// One field of a dialog. Its key names its value in the answer: at most 32
/// ASCII letters, digits or `_`.
#[derive(Debug, Clone, PartialEq)]
pub struct DialogInput {
    key: String,
    label: Text,
    kind: Kind,
}

impl DialogInput {
    fn new(key: &str, label: Text, kind: Kind) -> Self {
        Self {
            key: key.into(),
            label,
            kind,
        }
    }

    /// A line of text of at most `max_length` characters (1 to 1024).
    #[must_use]
    pub fn text(key: &str, label: Text, max_length: u16) -> Self {
        let initial = String::new();
        Self::new(
            key,
            label,
            Kind::Text {
                initial,
                max_length,
            },
        )
    }

    /// A checkbox, not ticked.
    #[must_use]
    pub fn checkbox(key: &str, label: Text) -> Self {
        Self::new(key, label, Kind::Checkbox(false))
    }

    /// One of 1 to 32 options, each an ID and what it shows; the first is chosen.
    #[must_use]
    pub fn choice<'a>(
        key: &str,
        label: Text,
        options: impl IntoIterator<Item = (&'a str, Text)>,
    ) -> Self {
        let options = options.into_iter().map(|(id, t)| (id.into(), t)).collect();
        Self::new(
            key,
            label,
            Kind::Choice {
                options,
                initial: 0,
            },
        )
    }

    /// A slider from `start` to `end`, in steps of `step` (0 for free), at `start`.
    #[must_use]
    pub fn slider(key: &str, label: Text, start: f32, end: f32, step: f32) -> Self {
        Self::new(key, label, Kind::Slider([start, end, step, start]))
    }

    /// What a text input starts with.
    #[must_use]
    pub fn initial_text(mut self, text: &str) -> Self {
        if let Kind::Text { initial, .. } = &mut self.kind {
            *initial = text.into();
        }
        self
    }

    /// Whether a checkbox starts ticked.
    #[must_use]
    pub const fn ticked(mut self) -> Self {
        if let Kind::Checkbox(initial) = &mut self.kind {
            *initial = true;
        }
        self
    }

    /// The index of the option that a choice starts on.
    #[must_use]
    pub const fn initial_option(mut self, index: u8) -> Self {
        if let Kind::Choice { initial, .. } = &mut self.kind {
            *initial = index;
        }
        self
    }

    /// Where a slider starts.
    #[must_use]
    pub const fn initial_number(mut self, value: f32) -> Self {
        if let Kind::Slider([_, _, _, initial]) = &mut self.kind {
            *initial = value;
        }
        self
    }
}

/// A form: a title, lines of text, inputs and 1 to 32 buttons.
#[derive(Debug, Clone, PartialEq)]
pub struct Dialog {
    title: Text,
    body: Vec<Text>,
    inputs: Vec<DialogInput>,
    buttons: Vec<(Text, Option<Text>)>,
}

impl Dialog {
    /// An empty dialog; add at least one button.
    #[must_use]
    pub const fn new(title: Text) -> Self {
        Self {
            title,
            body: Vec::new(),
            inputs: Vec::new(),
            buttons: Vec::new(),
        }
    }

    /// Adds a paragraph above the inputs; at most 32.
    #[must_use]
    pub fn body(mut self, line: Text) -> Self {
        self.body.push(line);
        self
    }

    /// Adds an input; at most 16.
    #[must_use]
    pub fn input(mut self, input: DialogInput) -> Self {
        self.inputs.push(input);
        self
    }

    /// Adds a button. The answer counts the buttons from 0.
    #[must_use]
    pub fn button(mut self, label: Text) -> Self {
        self.buttons.push((label, None));
        self
    }

    /// Adds a button with a tooltip.
    #[must_use]
    pub fn button_with_tooltip(mut self, label: Text, tooltip: Text) -> Self {
        self.buttons.push((label, Some(tooltip)));
        self
    }
}

#[cfg(orewyn_worlds)]
mod calls {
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
}
