//! A text that a plugin refused before the plugin that asked for it saw it.

/// `orewyn:player/answer-refused`: whose answer a player does not get to give.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AnswerRefused {
    /// The ID of the plugin that asked for the text.
    pub plugin: String,
    /// Which of its screens.
    pub screen: RefusedScreen,
}

/// The screen that the text was typed on, with the plugin's number for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum RefusedScreen {
    /// The text field of a menu on an anvil screen.
    Menu(u32),
    /// A dialog.
    Dialog(u32),
    /// A sign editor.
    Sign(u32),
}
