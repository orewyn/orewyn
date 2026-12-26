//! A command of a plugin that standard input or RCON runs: an event with no player,
//! and the answer that it collects
//! ([commands guide](../../../../docs/guides/commands.md#plugin-commands)).

use tokio::sync::oneshot;

use crate::model::command::{CommandSpec, Invocation, Syntax};

use super::Source;
use crate::kernel::events::chain::New;
use crate::kernel::events::wire::{Body, ConsoleCommand};
use crate::kernel::tick::State;

/// The event of a command.
const COMMAND: &str = "orewyn:player/command";
/// The most bytes that one command's answer holds.
const MAX_ANSWER: usize = 64 * 1024;

/// One command that waits for what its plugin says.
struct Waiting {
    console: u32,
    said: String,
    /// The RCON client; `None` for standard input.
    reply: Option<oneshot::Sender<String>>,
    /// Whether its event is over.
    done: bool,
    /// What the plugin said its result is.
    result: Option<i32>,
}

/// The plugin commands of the console and RCON that are under way.
#[derive(Default)]
pub(crate) struct Consoles {
    /// What the line of the console or RCON that runs now has said.
    pub(super) answer: Option<String>,
    next: u32,
    /// The commands to raise in this tick, each with its name.
    raise: Vec<(String, ConsoleCommand)>,
    waiting: Vec<Waiting>,
    /// Whether the line that just ran queued a command.
    queued: bool,
}

impl Consoles {
    /// Starts to collect what a plugin says to a command, and returns its number.
    pub(super) fn open(&mut self, reply: Option<oneshot::Sender<String>>) -> u32 {
        self.next = self.next.wrapping_add(1);
        self.waiting.push(Waiting {
            console: self.next,
            said: String::new(),
            reply,
            done: false,
            result: None,
        });
        self.next
    }

    /// Ends the command `console`: what its plugin said and the result it gave.
    pub(super) fn close(&mut self, console: u32) -> (String, Option<i32>) {
        let found = self.waiting.iter().position(|w| w.console == console);
        let found = found.map(|at| self.waiting.remove(at));
        found.map_or_else(Default::default, |w| (w.said, w.result))
    }
}

impl State {
    /// Keeps the result that a plugin gives a command.
    pub(super) fn console_result(&mut self, console: u32, value: i32) {
        for waiting in &mut self.consoles.waiting {
            if waiting.console == console {
                waiting.result = Some(value);
            }
        }
    }

    /// Whether the declaration of a syntax says `needs_player`.
    pub(super) fn needs_player(&self, name: &str, syntax: &Syntax) -> bool {
        self.manifests()
            .filter_map(|m| m.commands.get(name))
            .flat_map(|c| &c.syntaxes)
            .any(|s| s.needs_player && s.syntax == *syntax)
    }

    /// The world and region whose copy of the plugin gets a command with no player: the
    /// default world if the plugin runs there. A region plugin has no region of its own
    /// for it, so its first one gets it.
    fn console_place(&self, name: &str) -> Option<(String, Option<crate::model::RegionKey>)> {
        let owns = |m: &crate::plugin::Manifest| m.commands.contains_key(name);
        let default = self.worlds.default_world();
        let mut copies = self.slots.iter().filter(|s| s.on && owns(&s.manifest));
        // A copy of no world of its own, as at instance scope: the default world, or
        // else the first world that the plugin is enabled in.
        let mut unbound = copies.clone().filter(|s| s.world.is_none());
        if let Some(slot) = unbound.next() {
            let world = if slot.sees(default) {
                default.to_owned()
            } else {
                self.worlds.list().into_iter().find(|w| slot.sees(w))?
            };
            return Some((world, None));
        }
        let first = copies
            .clone()
            .find(|s| s.world.as_deref() == Some(default))
            .or_else(|| copies.next())?;
        let world = first.world.clone().unwrap_or_else(|| default.to_owned());
        Some((world, first.region))
    }

    /// Raises the event of a plugin's command that the console or RCON ran.
    ///
    /// # Errors
    ///
    /// What the console is told when it cannot run it.
    pub(super) fn queue_console(
        &mut self,
        by: &Source,
        spec: &CommandSpec,
        i: &Invocation,
        line: &str,
    ) -> Result<(), String> {
        let name = &spec.name;
        let syntax = spec.syntaxes.get(i.syntax);
        let player = by.executor.is_some_and(|e| self.player_id(e).is_some());
        if !player && syntax.is_some_and(|s| self.needs_player(name, s)) {
            return Err(format!("The command {name} needs a player"));
        }
        let call = self.call_of(by, spec, i)?;
        let console = self.consoles.open(None);
        let command = ConsoleCommand {
            console,
            line: line.strip_prefix('/').unwrap_or(line).to_owned(),
            call,
        };
        self.consoles.raise.push((name.clone(), command));
        self.consoles.queued = true;
        Ok(())
    }

    /// Keeps the RCON client of the line that just ran until its plugin has
    /// answered; gives it back if the line ran no plugin command.
    pub(crate) fn hold_for_plugin(
        &mut self,
        reply: Option<oneshot::Sender<String>>,
        said: &str,
    ) -> Option<oneshot::Sender<String>> {
        if !std::mem::take(&mut self.consoles.queued) {
            return reply;
        }
        if let Some(waiting) = self.consoles.waiting.last_mut() {
            said.clone_into(&mut waiting.said);
            waiting.reply = reply;
        }
        None
    }

    /// The events of the commands queued since the last tick. Called after the region
    /// map of this tick is made, so that each goes to a copy that runs.
    pub(crate) fn console_events(&mut self) -> Vec<New> {
        let mut events = Vec::new();
        for (name, command) in std::mem::take(&mut self.consoles.raise) {
            let Some((world, region)) = self.console_place(&name) else {
                let why = format!("The plugin of {name} does not run now");
                self.console_said(command.console, &why);
                self.console_done(command.console, false);
                continue;
            };
            events.push(New {
                event: COMMAND.to_owned(),
                world,
                region,
                body: Body::Console(command),
                reply: None,
            });
        }
        events
    }

    /// Adds what a plugin said to a command; the log gets it too.
    pub(crate) fn console_said(&mut self, console: u32, text: &str) {
        tracing::info!(target: "orewyn::console", "{text}");
        let found = self
            .consoles
            .waiting
            .iter_mut()
            .find(|w| w.console == console);
        if let Some(waiting) = found.filter(|w| w.said.len() + text.len() < MAX_ANSWER) {
            if !waiting.said.is_empty() {
                waiting.said.push('\n');
            }
            waiting.said.push_str(text);
        }
    }

    /// The event of a command is over.
    pub(crate) fn console_done(&mut self, console: u32, cancelled: bool) {
        if cancelled {
            self.console_said(console, "A plugin stopped the command");
        }
        for waiting in &mut self.consoles.waiting {
            waiting.done |= waiting.console == console;
        }
    }

    /// Answers RCON for every command whose event is over, after what the plugins said
    /// in this tick has arrived.
    pub(crate) fn finish_console_commands(&mut self) {
        let (done, waiting) = std::mem::take(&mut self.consoles.waiting)
            .into_iter()
            .partition::<Vec<_>, _>(|w| w.done);
        self.consoles.waiting = waiting;
        for command in done {
            if let Some(reply) = command.reply {
                // The client that asked may have gone.
                let _ = reply.send(command.said);
            }
        }
    }
}
