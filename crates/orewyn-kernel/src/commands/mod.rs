//! The one command registry: the built-in commands and those of plugins, for
//! players and for standard input
//! ([ADR-0157](../../../../docs/adr/ADR-0157-one-command-registry.md)).

mod answers;
mod asked;
mod backup;
mod beside;
mod block_arg;
mod block_data;
mod blocks;
mod book_data;
mod book_text;
mod builtin;
mod call;
mod call_kinds;
mod call_values;
mod completion;
mod console;
mod dialog;
mod difficulty;
mod effect;
mod entry;
mod env;
mod execute;
mod experience;
mod feedback;
mod fill;
mod forceload;
pub(crate) mod function;
mod game_test;
mod gamerule;
mod info;
mod items;
mod lists;
mod locate;
mod lookup;
mod message;
mod message_selectors;
mod moderation;
mod nested;
mod operations;
mod place;
mod placing;
mod players;
mod pregenerate;
mod profiler;
mod recipes;
mod report;
mod resolve;
mod said;
mod selector;
mod sound;
mod source;
pub(crate) use source::wrap;
mod specs;
mod summon;
mod tag;
mod talk;
mod transfer;
mod tree;
mod waypoint;
mod weather;
mod world;
mod worldborder;

use crate::model::command::{self, CommandSpec, Invocation};
use crate::model::{ClientAction, CommandLine, SignCommand};

pub(crate) use asked::Runs;
pub use asked::{AskKind, Asked};
pub(crate) use beside::{Held, Reply};
pub(crate) use completion::Completions;
pub(crate) use console::Consoles;
pub use env::CommandEnv;
pub use env::game_commands;
pub(crate) use locate::Locating;
pub(crate) use lookup::Lookups;
pub(crate) use moderation::REASON;
pub(crate) use placing::Placements;
pub use report::Success;
pub(crate) use said::Said;
pub(crate) use source::{Heard, Source};
pub(crate) use specs::SpecTables;

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// The level of standard input.
const CONSOLE_LEVEL: u8 = 4;

/// The command that a line means.
struct Parsed {
    spec: CommandSpec,
    invocation: Invocation,
}

/// A built-in command that matched.
pub(crate) type Run = fn(&mut State, &Source, &Invocation);

impl State {
    /// The operator level of a player.
    pub(crate) fn level_of(&self, player: EntityId) -> u8 {
        let handle = self.handles.ensure(player);
        self.worlds.client(handle).map_or(0, |r| r.operator)
    }

    /// Runs a line of standard input or, with `rcon`, of RCON, and returns what it said.
    pub(crate) fn run_console(&mut self, line: &str, rcon: bool) -> String {
        self.consoles.answer = Some(String::new());
        let source = Source {
            rcon,
            ..self.source(None)
        };
        // Why it did not run is part of what it said.
        if !self.left_to_proxy(&source, line) {
            let _ = self.run_from(&source, line);
        }
        self.consoles.answer.take().unwrap_or_default()
    }

    /// Finds the command and the syntax that a line means.
    fn parse_command(&self, source: &Source, line: &str) -> Result<Parsed, String> {
        let line = line.strip_prefix('/').unwrap_or(line);
        // The lines of a function share the commands of their level.
        match &self.functions.specs {
            Some((level, specs)) if *level == source.level => Self::parse_in(specs, line),
            _ => Self::parse_in(&self.specs(source.level), line),
        }
    }

    fn parse_in(specs: &[CommandSpec], line: &str) -> Result<Parsed, String> {
        let (name, args) = line.split_once(' ').unwrap_or((line, ""));
        let spec = specs
            .iter()
            .find(|s| s.is_called(name))
            .cloned()
            .ok_or_else(|| format!("Unknown or incomplete command: {name}"))?;
        let invocation = command::matches(&spec, args).map_err(|m| {
            let head = args.get(..m.at).unwrap_or(args);
            let why = m
                .why
                .unwrap_or_else(|| "Incorrect argument for command".to_owned());
            format!("{why}: {name} {head}<--[HERE]")
        })?;
        Ok(Parsed { spec, invocation })
    }

    /// Runs a command line, with or without its `/`. `Err` says why it did
    /// not run; the sender has been told.
    pub(crate) fn run_command(
        &mut self,
        player: Option<EntityId>,
        line: &str,
    ) -> Result<(), String> {
        let source = self.source(player);
        // A line that runs again after a lookup is logged once.
        if let Some(p) = player.filter(|_| !self.lookups.is_rerun()) {
            let line = line.strip_prefix('/').unwrap_or(line);
            if self.parse_command(&source, line).is_ok() {
                tracing::info!(target: "orewyn::command", "{} issued: /{line}", self.player_name(p));
            }
        }
        self.run_from(&source, line)
    }

    /// Runs a line that a player typed, whose message their client may have
    /// signed.
    pub(crate) fn run_typed(
        &mut self,
        player: Option<EntityId>,
        typed: &CommandLine,
    ) -> Result<(), String> {
        self.actions.saying.clone_from(&typed.said);
        let ran = self.run_command(player, &typed.line);
        self.actions.saying = None;
        ran
    }

    /// Runs the command of a clicked sign.
    pub(crate) fn run_sign_command(&mut self, player: EntityId, pos: [i32; 3], line: &str) {
        let source = self.sign_source(player, pos);
        let builtin = self
            .parse_command(&source, line)
            .is_ok_and(|p| self.builtin(&p.spec.name).is_some());
        if builtin {
            // Nobody is told why it failed.
            let _ = self.run_from(&source, line);
        } else if self.sign_command_call(player, pos, line).is_some() {
            // A plugin's command: the plugin hears it in the next tick.
            let line = line.strip_prefix('/').unwrap_or(line).to_owned();
            let command = SignCommand { line, sign: pos };
            self.raise_screen(player, ClientAction::SignCommand(command));
        }
    }

    /// Runs a line that was sent. If it waits for a name, all of it runs again later.
    fn run_from(&mut self, source: &Source, line: &str) -> Result<(), String> {
        let name = line.trim_start_matches('/').split(' ').next();
        let name = name.unwrap_or_default();
        let _run =
            tracing::info_span!(parent: None, "minecraft.command.execute", minecraft.command.name = name)
                .entered();
        let ran = self.run_part(source, line);
        self.wait_for_name(source, line);
        ran
    }

    /// Runs a command that is a line or the end of one.
    fn run_part(&mut self, source: &Source, line: &str) -> Result<(), String> {
        let ran = self.try_command(source, line);
        if let Err(why) = ran.as_ref()
            && !why.is_empty()
        {
            self.reply(source, why);
        }
        ran
    }

    /// Whether a line of a function is a command that it can run.
    fn check_line(specs: &[CommandSpec], line: &str) -> Result<(), String> {
        let Parsed { spec, invocation } = Self::parse_in(specs, line)?;
        if spec.name == "execute"
            && invocation.args.contains_key("chain")
            && let Some(command) = execute::command_of(invocation.arg("chain"))?
        {
            return Self::check_line(specs, command);
        }
        Ok(())
    }

    fn try_command(&mut self, source: &Source, line: &str) -> Result<(), String> {
        let Parsed { spec, invocation } = self.parse_command(source, line)?;
        if let Some(b) = self.builtin(&spec.name) {
            (b.run)(self, source, &invocation);
        } else if source.nested {
            self.run_plugin_now(source, &spec, &invocation, line)?;
        } else if source.player.is_none() {
            self.queue_console(source, &spec, &invocation, line)?;
        } else {
            // The plugin runs it on the reaction; this says if an argument
            // names nothing, which stops the reaction.
            self.call_of(source, &spec, &invocation)?;
            self.grant(&spec.name, source);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
