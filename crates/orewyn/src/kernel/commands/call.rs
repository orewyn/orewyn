//! What a matched command of a plugin means: which declaration it is and the
//! value of each argument, with players and positions resolved, so that no
//! plugin parses a line.

use crate::model::command::{ArgKind, CommandSpec, Invocation, Part};

use super::Source;
use crate::kernel::events::wire::{CommandCall, CommandValue};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

impl State {
    /// The declaration of a plugin that wrote the syntax that matched.
    fn pattern_of(&self, spec: &CommandSpec, i: &Invocation) -> Option<String> {
        let matched = spec.syntaxes.get(i.syntax)?;
        self.manifests()
            .find_map(|m| m.commands.get(&spec.name))?
            .syntaxes
            .iter()
            .find(|s| s.syntax == *matched)
            .map(|s| s.pattern.clone())
    }

    fn value(&self, by: &Source, kind: &ArgKind, text: &str) -> Result<CommandValue, String> {
        let not = |what: &str| format!("Not {what}: {text}");
        Ok(match kind {
            ArgKind::Int { .. } => {
                CommandValue::Int(text.parse().map_err(|_| not("a whole number"))?)
            }
            ArgKind::Bool => CommandValue::Bool(text == "true"),
            ArgKind::Position | ArgKind::BlockPos => {
                // As vanilla: a position is centred, a block position is a whole block.
                let at = self.vec3(by, text, matches!(kind, ArgKind::Position));
                CommandValue::Position(at.ok_or_else(|| not("a position"))?)
            }
            ArgKind::Player | ArgKind::Players => {
                let found = self.find(by, kind, text)?;
                if found.is_empty() {
                    return Err("No player was found".to_owned());
                }
                let handle = |p: EntityId| self.handles.ensure(p);
                CommandValue::Players(found.into_iter().map(handle).collect())
            }
            // A plugin's syntax takes players only.
            ArgKind::Word
            | ArgKind::Entity
            | ArgKind::Entities
            | ArgKind::Rotation
            | ArgKind::Text
            | ArgKind::Choice(_)
            | ArgKind::Block
            | ArgKind::BlockPredicate
            | ArgKind::Structure
            | ArgKind::Biome
            | ArgKind::Poi => CommandValue::Text(text.to_owned()),
        })
    }

    /// The call of a matched command of a plugin.
    ///
    /// # Errors
    ///
    /// What the sender is told when an argument names nothing.
    pub(super) fn call_of(
        &self,
        by: &Source,
        spec: &CommandSpec,
        i: &Invocation,
    ) -> Result<Option<CommandCall>, String> {
        let Some(pattern) = self.pattern_of(spec, i) else {
            return Ok(None);
        };
        let args = spec
            .syntaxes
            .get(i.syntax)
            .into_iter()
            .flatten()
            .filter_map(|p| match p {
                Part::Arg { name, kind } => Some(self.value(by, kind, i.arg(name))),
                Part::Literal(_) => None,
            })
            .collect::<Result<_, _>>()?;
        Ok(Some(CommandCall { pattern, args }))
    }

    /// The call that a player's line makes now, if it is a plugin's command
    /// that the player may run and every argument names something.
    pub(crate) fn command_call(&mut self, player: EntityId, line: &str) -> Option<CommandCall> {
        let source = self.source(Some(player));
        let found = self.parse_command(&source, line).ok()?;
        self.call_of(&source, &found.spec, &found.invocation)
            .ok()
            .flatten()
    }
}
