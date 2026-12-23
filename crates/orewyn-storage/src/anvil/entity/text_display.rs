//! Text displays.

use orewyn_protocol::{Nbt, NbtCompound};

use super::Display;
use super::fields::Fields;

nbt_fields! {
    /// The fields only text displays have.
    TextFields {
        /// The text component.
        text: Nbt = "text",
        /// The width at which lines wrap.
        line_width: i32 = "line_width",
        /// The background colour as ARGB.
        background: i32 = "background",
        /// The opacity of the text, 0 to 255 in a signed byte.
        text_opacity: i8 = "text_opacity",
        /// Whether the text has a shadow.
        shadow: bool = "shadow",
        /// Whether blocks do not hide the text.
        see_through: bool = "see_through",
        /// Whether the chat background colour is used.
        default_background: bool = "default_background",
        /// `center`, `left` or `right`.
        alignment: String = "alignment",
    }
}

/// A text display.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TextDisplay {
    /// The fields of every display.
    pub display: Display,
    /// The fields of the text.
    pub text: TextFields,
}

impl TextDisplay {
    pub(super) fn read(fields: &mut Fields<'_>) -> Self {
        Self {
            display: Display::read(fields),
            text: TextFields::read(fields),
        }
    }

    pub(super) fn write(&self, out: &mut NbtCompound) {
        self.display.write(out);
        self.text.write(out);
    }
}
