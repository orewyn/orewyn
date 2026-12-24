//! `orewyn:player/dialog-answer`.

use alloc::string::String;
use alloc::vec::Vec;

use super::{Event, Raised};
use crate::handles::PlayerHandle;

/// What one input of a dialog held.
#[derive(Debug, Clone, PartialEq)]
pub enum DialogValue {
    /// Of a text input, or the ID of the chosen option.
    Text(String),
    /// Of a checkbox.
    Flag(bool),
    /// Of a slider.
    Number(f32),
}

/// `orewyn:player/dialog-answer`: a click on a button of a dialog. React to it.
/// The host takes one answer to each dialog that it showed, and only values
/// that fit the inputs.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerDialogAnswer {
    /// The player.
    pub player: PlayerHandle,
    /// Orders this against other client events.
    pub seq: u64,
    /// The ID of the plugin that showed the dialog: compare it with your own.
    pub plugin: String,
    /// The plugin's number for the dialog.
    pub dialog: u32,
    /// The button, 0 first.
    pub button: u8,
    /// The key and value of each input, in the order of the dialog.
    pub values: Vec<(String, DialogValue)>,
}

impl PlayerDialogAnswer {
    fn value(&self, key: &str) -> Option<&DialogValue> {
        self.values.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    /// What a text input held, or the ID of the chosen option.
    #[must_use]
    pub fn text(&self, key: &str) -> Option<&str> {
        match self.value(key)? {
            DialogValue::Text(t) => Some(t),
            _ => None,
        }
    }

    /// Whether a checkbox was ticked.
    #[must_use]
    pub fn flag(&self, key: &str) -> Option<bool> {
        match self.value(key)? {
            DialogValue::Flag(b) => Some(*b),
            _ => None,
        }
    }

    /// The value of a slider.
    #[must_use]
    pub fn number(&self, key: &str) -> Option<f32> {
        match self.value(key)? {
            DialogValue::Number(n) => Some(*n),
            _ => None,
        }
    }
}

impl Event for PlayerDialogAnswer {
    const NAME: &'static str = "orewyn:player/dialog-answer";

    fn from_raised(raised: &Raised) -> Option<&Self> {
        match raised {
            Raised::PlayerDialogAnswer(p) => Some(p),
            _ => None,
        }
    }
}
