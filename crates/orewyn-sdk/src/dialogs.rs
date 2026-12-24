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
mod calls;
