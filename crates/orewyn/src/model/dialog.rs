//! A dialog that a plugin shows a player: vanilla's form screen with text,
//! inputs and buttons
//! ([ADR i0443](../../../docs/adr/i0443-plugin-dialogs.md)).

use serde::{Deserialize, Serialize};

use crate::model::menu::MenuId;
use crate::model::text::Text;

/// The most body lines of a dialog.
pub const DIALOG_BODY: usize = 32;
/// The most inputs of a dialog.
pub const DIALOG_INPUTS: usize = 16;
/// The most buttons of a dialog.
pub const DIALOG_BUTTONS: usize = 32;
/// The most options of a single-option input.
pub const DIALOG_OPTIONS: usize = 32;
/// The longest key of an input and ID of an option, in bytes.
pub const DIALOG_KEY: usize = 32;
/// The most characters that a text input takes.
pub const DIALOG_TEXT: u16 = 1024;

/// A dialog as one player sees it.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Dialog {
    /// Which dialog of which plugin it is.
    pub id: MenuId,
    /// The title.
    pub title: Text,
    /// Paragraphs above the inputs.
    pub body: Vec<Text>,
    /// The fields that the player fills in.
    pub inputs: Vec<DialogInput>,
    /// At least one.
    pub buttons: Vec<DialogButton>,
}

/// One field of a dialog.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DialogInput {
    /// The name of its value in the answer: ASCII letters, digits and `_`.
    pub key: String,
    /// The label.
    pub label: Text,
    /// What it takes.
    pub kind: InputKind,
}

/// What a field takes. The numbers are finite.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum InputKind {
    /// A line of text.
    Text {
        /// What it starts with.
        initial: String,
        /// The most characters, 1 to [`DIALOG_TEXT`].
        max_length: u16,
    },
    /// A checkbox.
    Boolean {
        /// Whether it starts ticked.
        initial: bool,
    },
    /// One of several options.
    Choice {
        /// Each ID with what the button shows.
        options: Vec<(String, Text)>,
        /// The index that it starts on.
        initial: usize,
    },
    /// A slider.
    Number {
        /// The lowest value.
        start: f32,
        /// The highest value.
        end: f32,
        /// The distance between values; `None` leaves them free.
        step: Option<f32>,
        /// Where it starts.
        initial: f32,
    },
}

/// A button; a click on it answers the dialog.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DialogButton {
    /// The label.
    pub label: Text,
    /// Shown on hover.
    pub tooltip: Option<Text>,
}

/// The value of one input in an answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DialogValue {
    /// Of a text input, or the option ID of a choice.
    Text(String),
    /// Of a checkbox.
    Flag(bool),
    /// Of a slider.
    Number(f32),
}

/// A player's answer to a dialog: the button they pressed and what the inputs held.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct DialogAnswer {
    /// Which dialog.
    pub dialog: MenuId,
    /// The button, 0 first.
    pub button: u8,
    /// The value of each input, by its key, in the order of the inputs.
    pub values: Vec<(String, DialogValue)>,
}

// Every number is finite: the host refuses others, and the edge drops them.
impl Eq for Dialog {}
impl Eq for DialogInput {}
impl Eq for InputKind {}
impl Eq for DialogValue {}
impl Eq for DialogAnswer {}
