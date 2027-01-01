//! One built-in command and the macro that writes the table of them.

use std::collections::BTreeMap;

use crate::model::command::{CommandSpec, parse_syntax};

use super::Run;
use crate::kernel::tick::State;

/// One built-in command.
pub(super) struct Builtin {
    pub name: &'static str,
    pub(super) aliases: &'static [&'static str],
    pub(super) level: u8,
    pub(super) description: &'static str,
    pub(super) syntaxes: &'static [&'static str],
    pub run: Run,
}

impl Builtin {
    #[cfg(test)]
    pub(super) const fn syntax_count(&self) -> usize {
        self.syntaxes.len()
    }

    /// The named permission that a permission plugin allows or denies.
    pub(super) fn permission(&self) -> String {
        format!("orewyn:command.{}", self.name)
    }

    /// The operator level that it needs: what the config says, or else vanilla's.
    pub(super) fn level_in(&self, levels: &BTreeMap<String, u8>) -> u8 {
        let said = levels.get(&self.permission());
        said.copied().unwrap_or(self.level)
    }

    pub(super) fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: self.name.to_owned(),
            aliases: self.aliases.iter().map(|a| (*a).to_owned()).collect(),
            level: self.level,
            description: self.description.to_owned(),
            // The table is checked by a test.
            syntaxes: self
                .syntaxes
                .iter()
                .filter_map(|s| parse_syntax(s).ok())
                .collect(),
        }
    }
}

impl State {
    /// The built-in command of a name, unless a plugin takes its place.
    pub(super) fn builtin(&self, name: &str) -> Option<&'static Builtin> {
        let found = super::builtin::ALL.iter().find(|b| b.name == name);
        found.filter(|_| !self.plugin_commands.iter().any(|c| c.spec.name == name))
    }
}

macro_rules! builtins {
    ($($name:literal $aliases:tt $level:literal $run:path, $description:literal, $syntaxes:tt;)*) => {
        /// Every built-in command.
        pub(super) const ALL: &[Builtin] = &[$(Builtin {
            name: $name,
            aliases: &$aliases,
            level: $level,
            description: $description,
            syntaxes: &$syntaxes,
            run: $run,
        }),*];
    };
}

pub(super) use builtins;
