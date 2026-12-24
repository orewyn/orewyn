//! The one command registry: the built-in commands and those of plugins, for
//! players and for standard input
//! ([ADR 0206](../../../../docs/adr/0206-one-command-registry.md)).

mod block_arg;
mod block_data;
mod blocks;
mod builtin;
mod call;
mod completion;
mod console;
mod dialog;
mod difficulty;
mod effect;
mod env;
mod execute;
mod feedback;
mod fill;
mod forceload;
mod gamerule;
mod info;
mod items;
mod lists;
mod locate;
mod lookup;
mod moderation;
mod players;
mod pregenerate;
mod recipes;
mod selector;
mod source;
mod switch;
mod talk;
mod transfer;
mod tree;
mod waypoint;
mod weather;
mod world;
mod worldborder;

use std::collections::BTreeMap;

use crate::model::command::{self, CommandSpec, Invocation};
use crate::plugin::Manifest;

pub(crate) use completion::Completions;
pub(crate) use console::Consoles;
pub use env::CommandEnv;
pub(crate) use locate::Locating;
pub(crate) use lookup::Lookups;
pub(crate) use moderation::REASON;
pub(crate) use source::Source;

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
    fn manifests(&self) -> impl Iterator<Item = &Manifest> {
        self.slots
            .iter()
            .filter(|s| s.on)
            .map(|s| &s.manifest)
            .chain(self.world_plugins.iter().map(|w| &w.manifest))
    }

    /// The level that each named permission needs: what the config says, or
    /// else the plugin's own default.
    pub(crate) fn permission_levels(&self) -> BTreeMap<String, u8> {
        let mut out: BTreeMap<String, u8> = self
            .manifests()
            .flat_map(|m| m.named_permissions.clone())
            .collect();
        for (name, level) in &self.commands.permissions {
            if let Some(l) = out.get_mut(name) {
                *l = *level;
            }
        }
        out
    }

    /// The commands that plugins add: one spec for each syntax, with the
    /// level that its sender needs now.
    fn plugin_specs(&self) -> Vec<CommandSpec> {
        let levels = self.permission_levels();
        let mut out = Vec::new();
        for m in self.manifests() {
            for (name, c) in &m.commands {
                for s in &c.syntaxes {
                    let needed = s
                        .permission
                        .as_ref()
                        .map_or(0, |p| levels.get(p).copied().unwrap_or(CONSOLE_LEVEL));
                    out.push(CommandSpec {
                        name: name.clone(),
                        aliases: Vec::new(),
                        level: needed,
                        description: c.description.clone(),
                        syntaxes: vec![s.syntax.clone()],
                    });
                }
            }
        }
        out
    }

    /// The commands that a sender of a level may run, by name, each with the
    /// syntaxes that the level allows.
    pub(crate) fn specs(&self, level: u8) -> Vec<CommandSpec> {
        let builtins = builtin::ALL
            .iter()
            .filter(|b| !self.commands.disabled.contains(b.name))
            .map(builtin::Builtin::spec);
        let mut out: Vec<CommandSpec> = builtins
            .chain(self.plugin_commands.iter().cloned())
            .filter(|s| s.level <= level)
            .collect();
        // Stable, so the syntaxes of a command keep their order.
        out.sort_by(|a, b| a.name.cmp(&b.name));
        out.dedup_by(|next, first| {
            let same = next.name == first.name;
            if same {
                first.syntaxes.append(&mut next.syntaxes);
            }
            same
        });
        out
    }

    /// The operator level of a player.
    pub(crate) fn level_of(&self, player: EntityId) -> u8 {
        let handle = self.handles.ensure(player);
        self.worlds.client(handle).map_or(0, |r| r.operator)
    }

    /// The names of the players online that `viewer` is told, sorted.
    pub(crate) fn online_names(&self, viewer: Option<EntityId>) -> Vec<String> {
        let players = self.named_players(viewer);
        let mut names: Vec<String> = players.map(|p| self.player_name(p)).collect();
        names.sort();
        names
    }

    /// Runs a line of standard input or, with `rcon`, of RCON, and returns what it said.
    pub(crate) fn run_console(&mut self, line: &str, rcon: bool) -> String {
        self.consoles.answer = Some(String::new());
        let source = Source {
            rcon,
            ..self.source(None)
        };
        // Why it did not run is part of what it said.
        let _ = self.run_from(&source, line);
        self.consoles.answer.take().unwrap_or_default()
    }

    /// Finds the command and the syntax that a line means.
    fn parse_command(&self, source: &Source, line: &str) -> Result<Parsed, String> {
        let line = line.strip_prefix('/').unwrap_or(line);
        let (name, args) = line.split_once(' ').unwrap_or((line, ""));
        let spec = self
            .specs(source.level)
            .into_iter()
            .find(|s| s.is_called(name))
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

    /// Runs a line that was sent. If it waits for a name, all of it runs again later.
    fn run_from(&mut self, source: &Source, line: &str) -> Result<(), String> {
        let ran = self.run_part(source, line);
        self.wait_for_name(source, line);
        ran
    }

    /// Runs a command that is a line or the end of one.
    fn run_part(&mut self, source: &Source, line: &str) -> Result<(), String> {
        let ran = self.try_command(source, line);
        // An empty reason says nothing: the line waits for a name.
        if let Err(why) = ran.as_ref()
            && !why.is_empty()
        {
            self.reply(source, why);
        }
        ran
    }

    /// The command of a line that `execute` is to run.
    fn parse_inner(&self, source: &Source, line: &str) -> Result<(), String> {
        let Parsed { spec, .. } = self.parse_command(source, line)?;
        if builtin::ALL.iter().any(|b| b.name == spec.name) {
            Ok(())
        } else {
            // `ponytail:` a plugin's command is an event of the line that was typed. Upgrade
            // path: an event that `execute` raises with its own source.
            Err("A plugin command cannot run from execute".to_owned())
        }
    }

    fn try_command(&mut self, source: &Source, line: &str) -> Result<(), String> {
        let Parsed { spec, invocation } = self.parse_command(source, line)?;
        if let Some(b) = builtin::ALL.iter().find(|b| b.name == spec.name) {
            (b.run)(self, source, &invocation);
        } else if source.player.is_none() {
            self.queue_console(source, &spec, &invocation, line)?;
        } else {
            // The plugin runs it on the reaction; this says if an argument
            // names nothing, which stops the reaction.
            self.call_of(source, &spec, &invocation)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
