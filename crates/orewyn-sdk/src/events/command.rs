//! `orewyn:player/command`: a player typed a command that exists and that the player has permission
//! to run. It also comes when standard input or RCON ran a command of a plugin. A cancel stops the
//! command. To add a command, do not handle this event. Write a `#[orewyn::command]` method (see
//! [`crate::cmd`]).

use alloc::string::String;
use alloc::vec::Vec;

use super::decisions::{Cancellable, FieldDef, Kind, Rule};
use super::{Event, Raised};
use crate::cmd::{Arg, Entity};
use crate::handles::PlayerHandle;
use crate::{BlockPos, Rotation, Vec3};

/// `orewyn:player/command`: a player typed a command that exists and that the player has permission
/// to run. It also comes when standard input or RCON ran a command of a plugin. A cancel stops the
/// command. To add a command, do not handle this event. Write a `#[orewyn::command]` method (see
/// [`crate::cmd`]).
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerCommand {
    /// Who typed it. `None` for standard input, RCON and functions that run by themselves.
    pub player: Option<PlayerHandle>,
    /// What `answer_console` takes, for a command that no player's line raised: from
    /// standard input or RCON, or run by a function or `execute`.
    pub console: Option<u32>,
    /// Orders this against other client events. 0 for the console.
    pub seq: u64,
    /// The line without its `/`.
    pub line: String,
    /// The plugin command that the line matched. `None` for a built-in command.
    pub call: Option<CommandCall>,
    /// The sign whose click ran it, at operator level 2 and from the middle of the sign.
    /// The player hears nothing of such a command.
    pub sign: Option<BlockPos>,
}

impl PlayerCommand {
    /// The command's name, the first word.
    #[must_use]
    pub fn name(&self) -> &str {
        self.args_of().0
    }

    /// The words after the name.
    pub fn args(&self) -> impl Iterator<Item = &str> {
        self.args_of().1.split_whitespace()
    }

    fn args_of(&self) -> (&str, &str) {
        let line = self.line.strip_prefix('/').unwrap_or(&self.line);
        line.split_once(' ').unwrap_or((line, ""))
    }
}

/// A line that matched a `#[orewyn::command]` of a plugin.
#[derive(Debug, Clone, PartialEq)]
pub struct CommandCall {
    /// The declaration that matched, such as `warp <place:a|b>`.
    pub pattern: String,
    /// One value for each argument of the declaration.
    pub args: Vec<Arg>,
    /// Who runs it, as whom and where.
    pub source: CommandSource,
}

/// Who runs a command, as whom and where. `execute` and functions change it.
#[derive(Debug, Clone, PartialEq)]
pub struct CommandSource {
    /// The player who sent the line. `None` for standard input, RCON and functions that run by
    /// themselves.
    pub sender: Option<Entity>,
    /// What `@s` means. `None` when it means nothing.
    pub executor: Option<Entity>,
    /// The ID of the world.
    pub world: String,
    /// The point that `~` counts from, at the feet.
    pub position: Vec3,
    /// Where it looks.
    pub rotation: Rotation,
    /// The operator level, 0 to 4.
    pub level: u8,
    /// Who hears what the command says.
    pub heard: CommandHeard,
}

impl CommandSource {
    /// The source of a command that no one sends: nothing executes it, at the origin of
    /// `world`, as an operator of level 2, saying nothing. Change its fields to suit.
    #[must_use]
    pub fn server(world: &str) -> Self {
        Self {
            sender: None,
            executor: None,
            world: world.into(),
            position: [0.0; 3].into(),
            rotation: [0.0; 2].into(),
            level: 2,
            heard: CommandHeard::Nothing,
        }
    }
}

/// Who hears what a command says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandHeard {
    /// Everything.
    All,
    /// Not why it failed: `execute` runs it for one of several.
    NoFailures,
    /// Nothing: a function or a sign runs it.
    Nothing,
}

/// The fields of `orewyn:player/command`.
pub const COMMAND_FIELDS: &[FieldDef] = &[FieldDef {
    field: "cancel",
    rule: Rule::Veto,
    kinds: &[Kind::Allow, Kind::Cancel],
}];

impl Event for PlayerCommand {
    const NAME: &'static str = "orewyn:player/command";

    fn from_raised(raised: &Raised) -> Option<&Self> {
        match raised {
            Raised::PlayerCommand(p) => Some(p),
            _ => None,
        }
    }
}

impl Cancellable for PlayerCommand {
    const FIELDS: &'static [FieldDef] = COMMAND_FIELDS;
}

/// `orewyn:player/command-suggest`: a player is typing an argument that a
/// `#[orewyn::suggests]` method completes. To answer it, write such a method
/// (see [`crate::cmd`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerCommandSuggest {
    /// Who is typing.
    pub player: PlayerHandle,
    /// Orders this against other client events.
    pub seq: u64,
    /// What `suggest` takes to answer.
    pub ticket: u32,
    /// The line up to the cursor, without its `/`.
    pub line: String,
    /// The declaration of the command.
    pub pattern: String,
    /// The name of the argument.
    pub argument: String,
    /// What is typed of it.
    pub typed: String,
}

impl Event for PlayerCommandSuggest {
    const NAME: &'static str = "orewyn:player/command-suggest";

    fn from_raised(raised: &Raised) -> Option<&Self> {
        match raised {
            Raised::PlayerCommandSuggest(p) => Some(p),
            _ => None,
        }
    }
}
