//! The types of dialog and what their buttons do.

use serde::{Deserialize, Serialize};

use crate::model::dialog::Dialog;
use crate::model::text::Text;

/// The longest address that a button opens, in characters.
pub const DIALOG_URL: usize = 2048;
/// The longest text that a button copies, in characters.
pub const DIALOG_COPY: usize = 4096;
/// The longest command that a button runs or suggests, in characters.
pub const DIALOG_COMMAND: usize = 256;

/// The type of a dialog, as vanilla has them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum DialogKind {
    /// Buttons of any number, and one that Escape presses.
    MultiAction {
        /// At least one.
        actions: Vec<DialogButton>,
        /// The button below them.
        exit: Option<DialogButton>,
    },
    /// One button.
    Notice(DialogButton),
    /// Two buttons; Escape presses `no`.
    Confirmation {
        /// The first button.
        yes: DialogButton,
        /// The second.
        no: DialogButton,
    },
    /// A button for each of some other dialogs.
    List {
        /// At least one.
        dialogs: Vec<Dialog>,
        /// The button below them.
        exit: Option<DialogButton>,
    },
    /// The server links that the player has.
    ServerLinks {
        /// The button below them.
        exit: Option<DialogButton>,
    },
}

impl DialogKind {
    /// The buttons, in the order that an answer counts them.
    #[must_use]
    pub fn buttons(&self) -> Vec<&DialogButton> {
        match self {
            Self::MultiAction { actions, exit } => actions.iter().chain(exit).collect(),
            Self::Notice(button) => vec![button],
            Self::Confirmation { yes, no } => vec![yes, no],
            Self::List { exit, .. } | Self::ServerLinks { exit } => exit.iter().collect(),
        }
    }
}

/// A button.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DialogButton {
    /// The label.
    pub label: Text,
    /// Shown on hover.
    pub tooltip: Option<Text>,
    /// What a click does.
    pub action: ButtonAction,
}

/// What a click on a button does. Only [`ButtonAction::Answer`] reaches the
/// instance; the client does the others itself.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ButtonAction {
    /// Answers the dialog, which raises `orewyn:player/dialog-answer`.
    Answer,
    /// Nothing but what every button does.
    Nothing,
    /// Asks the player whether to open this `http` or `https` address.
    OpenUrl(String),
    /// Puts this text in the clipboard.
    Copy(String),
    /// Puts this text in the chat box; the player sends it.
    Suggest(String),
    /// Runs this command as the player. `$(key)` stands for the value of the
    /// input with that key.
    Run(String),
    /// Shows another dialog.
    Show(Box<Dialog>),
}
