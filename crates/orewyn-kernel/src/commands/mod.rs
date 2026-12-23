//! The one command registry: the built-in commands and those of plugins, for
//! players and for standard input
//! ([ADR 0206](../../../../docs/adr/0206-one-command-registry.md)).

mod block_arg;
mod blocks;
mod builtin;
mod call;
mod env;
mod info;
mod items;
mod lists;
mod locate;
mod moderation;
mod players;
mod talk;
mod world;

use std::collections::BTreeMap;

use orewyn_model::command::{self, CommandSpec, Invocation};
use orewyn_model::{PlayerCommand, Text};
use orewyn_plugin::Manifest;

pub use env::CommandEnv;
pub(crate) use locate::Locating;

use crate::store::EntityId;
use crate::tick::State;

/// The level of standard input.
const CONSOLE_LEVEL: u8 = 4;

/// Who runs a command.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Source {
    /// The player; `None` for standard input.
    pub player: Option<EntityId>,
    /// The operator level.
    pub level: u8,
}

/// The command that a line means.
struct Parsed {
    spec: CommandSpec,
    invocation: Invocation,
}

/// A built-in command that matched.
pub(crate) type Run = fn(&mut State, Source, &Invocation);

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

    fn source(&self, player: Option<EntityId>) -> Source {
        Source {
            player,
            level: player.map_or(CONSOLE_LEVEL, |p| self.level_of(p)),
        }
    }

    /// The names of the players online, sorted.
    pub(crate) fn online_names(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .players
            .values()
            .map(|p| self.player_name(*p))
            .collect();
        names.sort();
        names
    }

    /// Answers the sender.
    pub(crate) fn reply(&mut self, to: Source, message: &str) {
        if let Some(p) = to.player {
            self.send_command(p, PlayerCommand::Message(Text::plain(message)));
        } else {
            if let Some(answer) = &mut self.console_answer {
                if !answer.is_empty() {
                    answer.push('\n');
                }
                answer.push_str(message);
            }
            tracing::info!(target: "orewyn::console", "{message}");
        }
    }

    /// Runs a console line and returns what it said.
    pub(crate) fn run_console(&mut self, line: &str) -> String {
        self.console_answer = Some(String::new());
        // Why it did not run is part of what it said.
        let _ = self.run_command(None, line);
        self.console_answer.take().unwrap_or_default()
    }

    /// Finds the command and the syntax that a line means.
    fn parse_command(&self, source: Source, line: &str) -> Result<Parsed, String> {
        let line = line.strip_prefix('/').unwrap_or(line);
        let (name, args) = line.split_once(' ').unwrap_or((line, ""));
        let spec = self
            .specs(source.level)
            .into_iter()
            .find(|s| s.is_called(name))
            .ok_or_else(|| format!("Unknown or incomplete command: {name}"))?;
        let invocation = command::matches(&spec, args).map_err(|m| {
            let head = args.get(..m.at).unwrap_or(args);
            format!("Incorrect argument for command: {name} {head}<--[HERE]")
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
        let ran = self.try_command(source, line);
        if let Err(why) = &ran {
            self.reply(source, why);
        }
        ran
    }

    fn try_command(&mut self, source: Source, line: &str) -> Result<(), String> {
        let Parsed { spec, invocation } = self.parse_command(source, line)?;
        if let Some(p) = source.player {
            let line = line.strip_prefix('/').unwrap_or(line);
            tracing::info!(target: "orewyn::command", "{} issued: /{line}", self.player_name(p));
        }
        if let Some(b) = builtin::ALL.iter().find(|b| b.name == spec.name) {
            (b.run)(self, source, &invocation);
        } else if source.player.is_none() {
            // ponytail: a plugin command is an event of a player. Upgrade
            // path: an event body with no player, with the console of 0.7.0.
            return Err("A plugin command needs a player".to_owned());
        } else {
            // The plugin runs it on the reaction; this says if an argument
            // names nothing, which stops the reaction.
            self.call_of(source, &spec, &invocation)?;
        }
        Ok(())
    }

    /// Sends a player its operator level and the tree of what it may run.
    pub(crate) fn send_tree(&mut self, player: EntityId) {
        let level = self.level_of(player);
        self.send_command(player, PlayerCommand::OperatorLevel(level));
        let tree = command::tree(&self.specs(level));
        self.send_command(player, PlayerCommand::CommandTree(tree));
    }

    /// Sends every player its tree again, and publishes the permission levels
    /// that plugins check.
    pub(crate) fn publish_commands(&mut self) {
        // Kept here, because the plugins are away while their events run.
        self.plugin_commands = self.plugin_specs();
        self.worlds.set_permissions(self.permission_levels());
        let players: Vec<_> = self.players.values().copied().collect();
        for p in players {
            self.send_tree(p);
        }
    }

    /// Completes what a player types.
    pub(crate) fn suggest(&mut self, player: EntityId, id: i32, line: &str) {
        let specs = self.specs(self.level_of(player));
        let found = command::suggest(&specs, &self.online_names(), line);
        self.send_command(player, PlayerCommand::Suggestions { id, found });
    }
}

#[cfg(test)]
mod tests;
