//! A plugin's command that `execute`, `return run` or a function runs: the plugin is
//! called now, so that what it changes and its result are there for the next line
//! ([ADR i1543](../../../../docs/adr/i1543-plugin-commands-run-where-they-stand.md)).

use crate::model::command::{CommandSpec, Invocation};

use super::Source;
use crate::kernel::events::chain::New;
use crate::kernel::events::wire::{Body, ConsoleCommand, Reaction};
use crate::kernel::tick::State;

/// The event of a command.
const COMMAND: &str = "orewyn:player/command";

impl State {
    /// The copy that runs the command `name` in a world at a point: of the copies of a
    /// region plugin the one of the point's region, else the first of the world.
    fn command_slot(&self, name: &str, world: &str, at: [f64; 3]) -> Option<usize> {
        let region = self.region_at_point(world, at);
        let owns = |i: &usize| {
            self.slots
                .get(*i)
                .is_some_and(|s| s.on && s.manifest.commands.contains_key(name) && s.sees(world))
        };
        let mut all = (0..self.slots.len()).filter(owns).peekable();
        let first = all.peek().copied();
        all.find(|i| self.slots.get(*i).is_some_and(|s| s.region == region))
            .or(first)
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
        let slot = self.command_slot(name, &by.world, by.position);
        let slot = slot.ok_or_else(gone)?;
        let Some(call) = self.call_of(by, spec, i)? else {
            return Ok(());
        };
        let console = self.consoles.open(None);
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
        let out = self.call_with(slot, |input| input.react = vec![reaction]);
        let ran = out.is_ok();
        if let Ok(out) = out {
            let raised = self.accept(slot, out);
            self.deferred.extend(raised.into_iter().map(|r| New {
                event: r.event,
                world: r.world,
                region: r.region,
                body: Body::Custom(r.payload),
                reply: None,
            }));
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
