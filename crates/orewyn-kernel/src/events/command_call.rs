//! The command of a plugin that a line matched, as it crosses to the plugin.

use orewyn_contracts::contracts::Handle;

/// A command of a plugin that matched a line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandCall {
    /// The declaration, as the plugin wrote it.
    pub pattern: String,
    /// One value for each argument of the declaration, in its order.
    pub args: Vec<CommandValue>,
    /// Who runs it, as whom and where.
    pub source: CommandSource,
    /// Names the message argument of a typed line, to send it on.
    pub message: Option<uuid::Uuid>,
}

/// Who runs a command, as whom and where.
#[derive(Debug, Clone, PartialEq)]
pub struct CommandSource {
    /// The player who sent the line.
    pub sender: Option<CommandEntity>,
    /// What `@s` means.
    pub executor: Option<CommandEntity>,
    /// The ID of the world.
    pub world: String,
    /// The point that `~` counts from, at the feet.
    pub position: [f64; 3],
    /// `[yaw, pitch]`.
    pub rotation: [f32; 2],
    /// Whether `^` and `facing` count from the eyes of the executor.
    pub eyes: bool,
    /// The operator level.
    pub level: u8,
    /// What the instance issued the source with: opaque to the plugin, which passes it back.
    pub origin: u32,
    /// Who hears what the command says.
    pub heard: Heard,
}

// Positions and rotations are finite, never `NaN`.
impl Eq for CommandSource {}

/// How much of what a command says is heard. Each hears less than the one before.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Heard {
    /// Everything.
    All,
    /// Not why it failed: `execute` runs it for each of several.
    NoFailures,
    /// A sign or a function runs it.
    Nothing,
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
    /// Yaw and pitch, with `~` already counted from the source.
    Rotation([f32; 2]),
    /// Two coordinates, `x z`, with `~` already counted.
    Pair([f64; 2]),
    /// The two ends of a range, at least one.
    Range(Option<f64>, Option<f64>),
    /// The entities that a name, a UUID or a selector means, at least one.
    Entities(Vec<CommandEntity>),
    /// One player who may be offline.
    Profiles(Vec<CommandProfile>),
    /// An optional argument that was left out.
    Absent,
    /// The names under which the scoreboard keeps the holders meant, at least one.
    Holders(Vec<String>),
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
    /// The world it is in.
    pub world: String,
    /// `[yaw, pitch]`.
    pub rotation: [f32; 2],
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
