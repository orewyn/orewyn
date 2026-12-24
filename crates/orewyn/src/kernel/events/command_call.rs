//! The command of a plugin that a line matched, as it crosses to the plugin.

use crate::plugin::contracts::Handle;

/// A command of a plugin that matched a line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandCall {
    /// The declaration, as the plugin wrote it.
    pub pattern: String,
    /// One value for each argument of the declaration, in its order.
    pub args: Vec<CommandValue>,
}

/// The value of an argument of a command.
#[derive(Debug, Clone, PartialEq)]
pub enum CommandValue {
    /// A word, a choice or the rest of the line.
    Text(String),
    /// A whole number.
    Int(i32),
    /// `true` or `false`.
    Bool(bool),
    /// The players that a name or a selector means, at least one.
    Players(Vec<Handle>),
    /// A point, with `~` already counted from the sender.
    Position([f64; 3]),
}

// A position is a finite number plus a finite number, never `NaN`.
impl Eq for CommandValue {}

/// A command of a plugin that standard input or RCON ran.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsoleCommand {
    /// What the plugin answers to.
    pub console: u32,
    /// The line without its `/`.
    pub line: String,
    /// The declaration that matched.
    pub call: Option<CommandCall>,
}
