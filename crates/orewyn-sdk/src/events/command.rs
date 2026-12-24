//! `orewyn:player/command`: a player, standard input or RCON ran a command.

use alloc::string::String;
use alloc::vec::Vec;

use super::decisions::{Cancellable, FieldDef, Kind, Rule};
use super::{Event, Raised};
use crate::cmd::Arg;
use crate::handles::PlayerHandle;

/// `orewyn:player/command`: a player typed a command that exists and that the
/// player may run, or standard input or RCON ran a command of a plugin. A cancel stops it. To add a command, do not handle this
/// event: write a `#[orewyn::command]` method (see [`crate::cmd`]).
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerCommand {
    /// Who typed it; `None` for standard input and RCON.
    pub player: Option<PlayerHandle>,
    /// For standard input and RCON: what `answer_console` takes.
    pub console: Option<u32>,
    /// Orders this against other client events; 0 for the console.
    pub seq: u64,
    /// The line without its `/`.
    pub line: String,
    /// The plugin command that the line matched; `None` for a built-in one.
    pub call: Option<CommandCall>,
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
