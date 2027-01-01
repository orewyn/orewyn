//! A command of a plugin that standard input or RCON runs: an event with no player,
//! and the answer that it collects
//! ([commands guide](../../../../docs/guides/commands.md#plugin-commands)).

use tokio::sync::oneshot;
use uuid::Uuid;

use crate::model::command::{CommandSpec, Invocation, Syntax};

use super::{Asked, Source};
use crate::kernel::events::chain::New;
use crate::kernel::events::wire::{Body, ConsoleCommand};
use crate::kernel::tick::State;

/// The event of a command.
const COMMAND: &str = "orewyn:player/command";
/// The most bytes that one command's answer holds.
const MAX_ANSWER: usize = 64 * 1024;

/// One command that waits for what its plugin says.
pub(super) struct Waiting {
    console: u32,
    said: String,
    /// The RCON client; `None` for standard input.
    reply: Option<oneshot::Sender<String>>,
    /// Whether its event is over.
    done: bool,
    /// The operator level of who ran it, and the level that the line was given.
    level: (u8, Option<u8>),
    /// Whether it came over RCON.
    rcon: bool,
    /// The plugin whose command it is, and the player who sent the line, if one did.
    owner: (Option<String>, Option<Uuid>),
    /// What the plugin said its result is.
    pub(super) result: Option<i32>,
    /// The tick until which the plugin keeps it open after its event.
    pub(super) until: Option<u64>,
}

/// The plugin commands of the console and RCON that are under way.
#[derive(Default)]
pub(crate) struct Consoles {
    /// What the line of the console or RCON that runs now has said.
    pub(super) answer: Option<String>,
    next: u32,
    /// The commands to raise in this tick, each with its name.
    raise: Vec<(String, ConsoleCommand)>,
    pub(super) waiting: Vec<Waiting>,
    /// Whether the line that just ran queued a command.
    queued: bool,
}

impl Waiting {
    /// Whether this is the command `console` and one of `plugin`, which alone adds to its
    /// answer, sets its result and runs lines as part of it.
    pub(super) fn is(&self, console: u32, plugin: &str) -> bool {
        self.console == console && self.owner.0.as_deref() == Some(plugin)
    }

    pub(super) fn say(&mut self, text: &str) {
        if self.said.len() + text.len() < MAX_ANSWER {
            if !self.said.is_empty() {
                self.said.push('\n');
            }
            self.said.push_str(text);
        }
    }
}

impl Consoles {
    /// Starts to collect what a plugin says to a command, and returns its number.
    pub(super) fn open(&mut self, by: &Source, owner: (Option<String>, Option<Uuid>)) -> u32 {
        self.next = self.next.wrapping_add(1);
        self.waiting.push(Waiting {
            console: self.next,
            said: String::new(),
            reply: None,
            rcon: by.rcon,
            owner,
            done: false,
            result: None,
            until: None,
            level: (by.level, by.given),
        });
        self.next
    }

    /// Gives the command `console` of `plugin` the result `value`, if it waits and the
    /// plugin gave it none.
    pub(super) fn result_of(&mut self, console: u32, plugin: &str, value: i32) {
        let found = self.waiting.iter_mut().find(|w| w.is(console, plugin));
        if let Some(waiting) = found {
            waiting.result.get_or_insert(value);
        }
    }

    /// The levels of the command that `ask` is part of, if it waits: only its plugin runs lines
    /// at them, and only for its sender.
    pub(super) fn level(&self, ask: &Asked) -> Option<(u8, Option<u8>)> {
        let mut waiting = self.waiting.iter();
        let found = waiting.find(|w| w.is(ask.console, &ask.plugin) && w.owner.1 == ask.sender);
        found.map(|w| w.level)
    }

    /// Whether a function runs a command of the plugin of `ask` for its sender, whose own
    /// level is `own`: the command has a higher one that nothing gave.
    pub(super) fn in_function(&self, ask: &Asked, own: u8) -> bool {
        self.waiting.iter().any(|w| {
            let same = w.owner.0.as_deref() == Some(&ask.plugin) && w.owner.1 == ask.sender;
            same && w.level.0 > own && w.level.1.is_none()
        })
    }

    /// Whether the command `console` of `plugin` came over RCON.
    pub(super) fn rcon(&self, console: u32, plugin: &str) -> bool {
        self.waiting.iter().any(|w| w.is(console, plugin) && w.rcon)
    }

    /// Ends the command `console`: what its plugin said and the result it gave.
    pub(super) fn close(&mut self, console: u32) -> (String, Option<i32>) {
        let found = self.waiting.iter().position(|w| w.console == console);
        let found = found.map(|at| self.waiting.remove(at));
        found.map_or_else(Default::default, |w| (w.said, w.result))
    }
}

impl State {
    /// Whether the declaration of a syntax says `needs_player`.
    pub(super) fn needs_player(&self, name: &str, syntax: &Syntax) -> bool {
        self.manifests()
            .filter_map(|m| m.commands.get(name))
            .flat_map(|c| &c.syntaxes)
            .any(|s| s.needs_player && s.syntax == *syntax)
    }

    /// The world of a command with no player, the default world, if a plugin that runs has it.
    fn console_place(&self, name: &str) -> Option<String> {
        self.slots
            .iter()
            .any(|s| s.manifest.commands.contains_key(name))
            .then(|| self.worlds.default_world().to_owned())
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
        let owner = (self.command_plugin(name), None);
        let console = self.consoles.open(by, owner);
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

    /// Posts the commands that no tick has raised, when the loop ends.
    pub(crate) fn post_console(&mut self) {
        let queued = self.console_events();
        self.post(queued);
    }

    /// The events of the commands queued since the last tick.
    pub(crate) fn console_events(&mut self) -> Vec<New> {
        let mut events = Vec::new();
        for (name, command) in std::mem::take(&mut self.consoles.raise) {
            let Some(world) = self.console_place(&name) else {
                let why = format!("The plugin of {name} does not run now");
                self.console_said(command.console, &why);
                self.console_done(command.console, false);
                continue;
            };
            events.push(New {
                event: COMMAND.to_owned(),
                world,
                body: Body::Console(command),
                reply: None,
            });
        }
        events
    }

    /// Adds what the instance says about a command; the log gets it too.
    fn console_said(&mut self, console: u32, text: &str) {
        tracing::info!(target: "orewyn::console", "{text}");
        let mut waiting = self.consoles.waiting.iter_mut();
        if let Some(waiting) = waiting.find(|w| w.console == console) {
            waiting.say(text);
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

    /// Answers RCON for every command whose event is over and that no plugin keeps open,
    /// after what the plugins said in this tick has arrived.
    pub(crate) fn finish_console_commands(&mut self) {
        let tick = self.tick;
        let (done, waiting) = std::mem::take(&mut self.consoles.waiting)
            .into_iter()
            .partition::<Vec<_>, _>(|w| w.done && w.until.is_none_or(|until| until <= tick));
        self.consoles.waiting = waiting;
        for mut command in done {
            if command.until.is_some() {
                let why = "The plugin of the command did not finish it in time";
                tracing::info!(target: "orewyn::console", "{why}");
                command.say(why);
            }
            if let Some(reply) = command.reply {
                // The client that asked may have gone.
                let _ = reply.send(command.said);
            }
        }
    }
}
