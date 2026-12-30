//! What a client is told of the commands: its tree and its completions.

use std::collections::BTreeSet;

use crate::model::PlayerCommand;
use crate::model::command;

use super::{CONSOLE_LEVEL, SpecTables};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

impl State {
    /// Sends a player its operator level and the tree of what it may run.
    pub(crate) fn send_tree(&mut self, player: EntityId) {
        let level = self.level_of(player);
        self.send_command(player, PlayerCommand::OperatorLevel(level));
        let tree = self.command_tree(player);
        self.send_command(player, PlayerCommand::CommandTree(tree));
    }

    /// The tree of what a player may run.
    pub(crate) fn command_tree(&self, player: EntityId) -> Vec<command::Node> {
        let mut tree = command::tree(&self.specs(self.level_of(player)));
        command::restrict(&mut tree, &command::tree(&self.specs(0)));
        tree
    }

    /// Sends every player its tree again, and publishes the permission levels
    /// that plugins check.
    pub(crate) fn publish_commands(&mut self) {
        // Kept here, because the plugins are away while their events run.
        self.plugin_commands = self.plugin_specs();
        self.spec_tables = SpecTables::default();
        self.worlds.set_permissions(self.permission_levels());
        self.worlds.set_access(crate::kernel::Lists {
            access: std::sync::Arc::clone(&self.commands.access),
            offline_id: self.commands.offline_id,
        });
        // The same plugins decide which cookies a login asks for.
        let cookies: BTreeSet<String> = self.manifests().flat_map(|m| m.cookies.clone()).collect();
        self.events.want_cookies(cookies.into_iter().collect());
        let players: Vec<_> = self.players.values().copied().collect();
        for p in players {
            self.send_tree(p);
        }
    }

    /// Completes a console line. Only what the console can run is offered: no
    /// plugin command, which needs a player, and no `@s` or `@p`, which name
    /// the sender.
    pub(crate) fn complete_console(&self, line: &str) -> command::Suggestions {
        let mut specs = self.specs(CONSOLE_LEVEL).to_vec();
        // Of the plugins' commands, only what runs without a player.
        specs.retain_mut(|s| {
            let name = s.name.clone();
            s.syntaxes.retain(|x| !self.needs_player(&name, x));
            !s.syntaxes.is_empty()
        });
        let mut found = command::suggest(&specs, &self.online_names(None), line);
        found.items.retain(|i| i != "@s" && i != "@p");
        found
    }
}
