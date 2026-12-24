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
    /// A number with a fraction.
    Decimal(f64),
    /// A time, in ticks.
    Duration(u32),
    /// The entities that a name, a UUID or a selector means, at least one.
    Entities(Vec<CommandEntity>),
    /// One player who may be offline.
    Profile(CommandProfile),
    /// An optional argument that was left out.
    Absent,
}

/// An entity that a command names, as it was when the command ran.
#[derive(Debug, Clone, PartialEq)]
pub struct CommandEntity {
    /// Its UUID.
    pub uuid: String,
    /// Its type, such as `minecraft:zombie`.
    pub kind: String,
    /// Where it stands.
    pub position: [f64; 3],
    /// Its handle, when it is a player.
    pub player: Option<Handle>,
}

/// A player that a command names, online or not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandProfile {
    /// Their UUID.
    pub uuid: String,
    /// Their name.
    pub name: String,
    /// Their handle, when they are online.
    pub player: Option<Handle>,
}

// Positions and decimals are finite, never `NaN`.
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
