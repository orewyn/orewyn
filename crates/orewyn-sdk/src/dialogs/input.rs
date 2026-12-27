//! The inputs of a dialog.

use alloc::string::String;
use alloc::vec::Vec;

use crate::text::Text;

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Kind {
    Text {
        initial: String,
        max_length: u16,
        /// The most lines and the height, 0 for no limit and the client's.
        multiline: Option<(u8, u16)>,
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
    pub(super) key: String,
    pub(super) label: Text,
    pub(super) kind: Kind,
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
                multiline: None,
            },
        )
    }

    /// A checkbox, not ticked.
    #[must_use]
    pub fn checkbox(key: &str, label: Text) -> Self {
        Self::new(key, label, Kind::Checkbox(false))
    }

    /// One of 1 to 32 options, each an ID and what it shows. The first is chosen.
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

    /// Lets a text input take several lines. It takes at most `max_lines` (0 for no
    /// limit, at most 64) in a box `height` pixels high (0 for the client's, at
    /// most 512).
    #[must_use]
    pub const fn multiline(mut self, max_lines: u8, height: u16) -> Self {
        if let Kind::Text { multiline, .. } = &mut self.kind {
            *multiline = Some((max_lines, height));
        }
        self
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
