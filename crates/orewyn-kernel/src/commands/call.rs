//! What a matched command of a plugin means: which declaration it is and the
//! value of each argument, with players and positions resolved, so that no
//! plugin parses a line.

use crate::model::command::{CommandSpec, Invocation, Part, has_free_text};
use crate::model::{ClientAction, CommandLine};

use super::Source;
use crate::kernel::events::wire::{ClientEvent, CommandCall, CommandValue};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

impl State {
    /// The declaration of a plugin that wrote the syntax that matched, and how many of
    /// its optional arguments the syntax leaves out.
    pub(super) fn pattern_of(&self, spec: &CommandSpec, i: &Invocation) -> Option<(String, usize)> {
        let matched = spec.syntaxes.get(i.syntax)?;
        self.manifests()
            .find_map(|m| m.commands.get(&spec.name))?
            .syntaxes
            .iter()
            .find(|s| s.syntax == *matched)
            .map(|s| (s.pattern.clone(), s.omitted))
    }

    /// Whether the line that a player ran can hold words that they chose freely. So does a
    /// line that matches no command of theirs, and whatever is not known to be a line.
    pub(crate) fn line_has_free_text(&self, e: &ClientEvent) -> bool {
        let Some(player) = self.handles.resolve(e.player) else {
            return true;
        };
        let (source, line) = match &e.action {
            // A signed message is text of the sender, wherever the line has it.
            ClientAction::Command(typed) if typed.said.is_none() => {
                (self.source(Some(player)), &*typed.line)
            }
            ClientAction::SignCommand(c) => (self.sign_source(player, c.sign), c.line.as_str()),
            _ => return true,
        };
        let parsed = self.parse_command(&source, line);
        parsed.map_or(true, |p| has_free_text(&p.spec, &p.invocation))
    }

    /// The call of a matched command of a plugin.
    ///
    /// # Errors
    ///
    /// What the sender is told when an argument names nothing.
    pub(super) fn call_of(
        &mut self,
        by: &Source,
        spec: &CommandSpec,
        i: &Invocation,
    ) -> Result<Option<CommandCall>, String> {
        let Some((pattern, omitted)) = self.pattern_of(spec, i) else {
            return Ok(None);
        };
        let mut args = Vec::new();
        for part in spec.syntaxes.get(i.syntax).into_iter().flatten() {
            if let Part::Arg { name, kind, .. } = part {
                args.push(self.value(by, kind, i.arg(name))?);
            }
        }
        args.extend(std::iter::repeat_n(CommandValue::Absent, omitted));
        let source = self.command_source(by);
        Ok(Some(CommandCall {
            pattern,
            args,
            source,
            message: None,
        }))
    }

    /// The call that a player's line makes now, if it is a plugin's command
    /// that the player may run and every argument names something.
    pub(crate) fn command_call(&mut self, player: EntityId, line: &str) -> Option<CommandCall> {
        self.call_from(&self.source(Some(player)), line)
    }

    /// The same for a typed line, whose message is kept so that the plugin
    /// can send it on.
    pub(crate) fn typed_call(
        &mut self,
        player: EntityId,
        typed: &CommandLine,
    ) -> Option<CommandCall> {
        let mut call = self.command_call(player, &typed.line)?;
        call.message = typed.said.as_deref().map(|said| {
            let sender = self.uuid_of(player).unwrap_or_default();
            self.worlds.keep_message(sender, said);
            said.id
        });
        Some(call)
    }

    /// The same for a line that a click on the sign at `pos` runs.
    pub(crate) fn sign_command_call(
        &mut self,
        player: EntityId,
        pos: [i32; 3],
        line: &str,
    ) -> Option<CommandCall> {
        self.call_from(&self.sign_source(player, pos), line)
    }

    fn call_from(&mut self, source: &Source, line: &str) -> Option<CommandCall> {
        let found = self.parse_command(source, line).ok()?;
        let call = self.call_of(source, &found.spec, &found.invocation);
        // A name to look up is asked for when the line runs.
        // `ponytail:` a sign's plugin command that names a player whom no one has seen
        // does nothing. Upgrade path: that of `wait_for_name`.
        self.forget_wanted_name();
        call.ok().flatten()
    }
}
