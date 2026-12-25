//! A button of a dialog and what it does.

use alloc::boxed::Box;
use alloc::string::String;

use super::Dialog;
use crate::text::Text;

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Action {
    Answer,
    Nothing,
    OpenUrl(String),
    Copy(String),
    Suggest(String),
    Run(String),
    Show(u32, Box<Dialog>),
}

/// A button. A click answers the dialog unless another action is set; the
/// client does the other actions itself, and no event tells of them.
#[derive(Debug, Clone, PartialEq)]
pub struct DialogButton {
    pub(super) label: Text,
    pub(super) tooltip: Option<Text>,
    pub(super) action: Action,
}

impl From<Text> for DialogButton {
    fn from(label: Text) -> Self {
        Self::new(label)
    }
}

impl DialogButton {
    /// A button that answers the dialog.
    #[must_use]
    pub const fn new(label: Text) -> Self {
        Self {
            label,
            tooltip: None,
            action: Action::Answer,
        }
    }

    /// Shown on hover.
    #[must_use]
    pub fn tooltip(mut self, tooltip: Text) -> Self {
        self.tooltip = Some(tooltip);
        self
    }

    fn does(mut self, action: Action) -> Self {
        self.action = action;
        self
    }

    /// Only does what every button does, such as close the dialog.
    #[must_use]
    pub fn nothing(self) -> Self {
        self.does(Action::Nothing)
    }

    /// Asks the player whether to open this `http` or `https` address.
    #[must_use]
    pub fn open_url(self, url: &str) -> Self {
        self.does(Action::OpenUrl(url.into()))
    }

    /// Puts this text in the player's clipboard.
    #[must_use]
    pub fn copy(self, text: &str) -> Self {
        self.does(Action::Copy(text.into()))
    }

    /// Puts this text in the chat box, for the player to send or not.
    #[must_use]
    pub fn suggest(self, text: &str) -> Self {
        self.does(Action::Suggest(text.into()))
    }

    /// Runs this command as the player, with the player's permissions; `$(key)`
    /// stands for the value of the input with that key. For a command that
    /// needs an operator level, the client shows it and asks first.
    #[must_use]
    pub fn run_command(self, command: &str) -> Self {
        self.does(Action::Run(command.into()))
    }

    /// Shows another dialog, which has its own number for its answers.
    #[must_use]
    pub fn show(self, number: u32, dialog: Dialog) -> Self {
        self.does(Action::Show(number, Box::new(dialog)))
    }
}
