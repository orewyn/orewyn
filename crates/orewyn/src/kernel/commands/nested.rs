//! A plugin's command that `execute`, `return run` or a function runs: the plugin is
//! called now, so that what it changes and its result are there for the next line
//! ([ADR-0565](../../../../docs/adr/ADR-0565-plugin-commands-run-where-they-stand.md)).

use crate::kernel::slot::port::PluginCall;
use crate::model::command::{CommandSpec, Invocation};

use super::Source;
use crate::kernel::events::wire::{Body, ConsoleCommand, Reaction};
use crate::kernel::tick::State;

/// The event of a command.
const COMMAND: &str = "orewyn:player/command";

impl State {
    /// The plugin that runs the command `name`.
    fn command_slot(&self, name: &str) -> Option<usize> {
        self.slots
            .iter()
            .position(|s| s.manifest.commands.contains_key(name))
    }

    /// The ID of the plugin that runs the command `name`.
    pub(super) fn command_plugin(&self, name: &str) -> Option<String> {
        let slot = &self.slots[self.command_slot(name)?];
        Some(slot.id().as_str().to_owned())
    }

    /// Runs a plugin's command now and keeps its result for `return run`.
    ///
    /// # Errors
    ///
    /// What the sender is told when it cannot run.
    pub(super) fn run_plugin_now(
        &mut self,
        by: &Source,
        spec: &CommandSpec,
        i: &Invocation,
        line: &str,
    ) -> Result<(), String> {
        let name = &spec.name;
        let player = by.executor.is_some_and(|e| self.player_id(e).is_some());
        let syntax = spec.syntaxes.get(i.syntax);
        if !player && syntax.is_some_and(|s| self.needs_player(name, s)) {
            return Err(format!("The command {name} needs a player"));
        }
        let gone = || format!("The plugin of {name} does not run now");
        let slot = self.command_slot(name);
        let slot = slot
            .filter(|&i| self.slots.get(i).is_some_and(|s| !s.pause.is_paused()))
            .ok_or_else(gone)?;
        let Some(call) = self.call_of(by, spec, i)? else {
            return Ok(());
        };
        self.charge_call()?;
        let sender = by.player.and_then(|p| self.player_id(p));
        let owner = (self.command_plugin(name), sender);
        let console = self.consoles.open(by, owner);
        let reaction = Reaction {
            event: COMMAND.to_owned(),
            // No other event is its child.
            id: 0,
            world: by.world.clone(),
            body: Body::Console(ConsoleCommand {
                console,
                line: line.strip_prefix('/').unwrap_or(line).to_owned(),
                call: Some(call),
            }),
            fields: Vec::new(),
        };
        let out = self.call_with(slot, PluginCall::NestedCommand, |input| {
            input.react = vec![reaction];
        });
        let ran = out.is_ok();
        if let Ok(out) = out {
            let raised = self.accept(slot, out);
            self.defer_raised(raised);
        }
        self.apply_ops();
        let (said, result) = self.consoles.close(console);
        if by.player.is_none()
            && !said.is_empty()
            && let Some(answer) = &mut self.consoles.answer
        {
            if !answer.is_empty() {
                answer.push('\n');
            }
            answer.push_str(&said);
        }
        if !ran {
            return Err(gone());
        }
        self.functions.outcome = Some(result.unwrap_or(1));
        Ok(())
    }
}
