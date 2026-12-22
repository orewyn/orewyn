//! `loam:player/command`: a player ran a command.

use alloc::string::String;

use super::decisions::{Cancellable, FieldDef, Kind, Rule};
use super::{Event, Raised};
use crate::handles::PlayerHandle;

/// `loam:player/command`: a player typed a command that exists and that the
/// player may run. A cancel stops it. The plugin that adds a command reacts
/// to this event and compares [`name`](Self::name) with its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerCommand {
    /// Who typed it.
    pub player: PlayerHandle,
    /// Orders this against other client events.
    pub seq: u64,
    /// The line without its `/`.
    pub line: String,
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

/// The fields of `loam:player/command`.
pub const COMMAND_FIELDS: &[FieldDef] = &[FieldDef {
    field: "cancel",
    rule: Rule::Veto,
    kinds: &[Kind::Allow, Kind::Cancel],
}];

impl Event for PlayerCommand {
    const NAME: &'static str = "loam:player/command";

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
