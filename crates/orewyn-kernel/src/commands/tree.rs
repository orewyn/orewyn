//! What a client is told of the commands: its tree and its completions.

use std::collections::BTreeSet;

use crate::model::PlayerCommand;
use crate::model::command;

use super::{Connections, SpecTables};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::worlds::permissions::operator::GAME_MASTER_BLOCKS;

/// The operator level from which a client opens the screens of the game master blocks.
const SCREEN_LEVEL: u8 = 2;

impl State {
    /// Sends a player its operator level and the tree of what it may run.
    pub(crate) fn send_tree(&mut self, player: EntityId) {
        let level = self.told_level(player);
        self.send_command(player, PlayerCommand::OperatorLevel(level));
        let tree = self.tree_command(player);
        self.send_command(player, tree);
    }

    /// The command that gives a player's client its tree. Behind a proxy it carries what
    /// plugins say of the proxy's commands, which the proxy runs
    /// ([ADR-3548](../../../../docs/adr/ADR-3548-a-game-instance-tells-the-proxy-who-may-run-its-commands.md)).
    pub(crate) fn tree_command(&self, player: EntityId) -> PlayerCommand {
        let tree = self.command_tree(player);
        match self.commands.connections {
            Connections::Here => PlayerCommand::CommandTree(tree),
            Connections::Proxy => PlayerCommand::ProxyTree(tree, self.said_of_proxys(player)),
        }
    }

    /// The operator level that a player's client is told. It gives the player no rights.
    pub(crate) fn told_level(&self, player: EntityId) -> u8 {
        let level = self.level_of(player);
        if self.player_may(player, GAME_MASTER_BLOCKS) {
            level.max(SCREEN_LEVEL)
        } else {
            level
        }
    }

    /// The tree of what a player may run.
    pub(crate) fn command_tree(&self, player: EntityId) -> Vec<command::Node> {
        let mut tree = command::tree(&self.specs_of(&self.source(Some(player))));
        command::restrict(&mut tree, &command::tree(&self.specs(0)));
        tree
    }

    /// Sends every player its tree again, and publishes the permission levels
    /// that plugins check.
    pub(crate) fn publish_commands(&mut self) {
        // Kept here, because the plugins are away while their events run.
        self.plugin_commands = self.plugin_specs();
        self.spec_tables = SpecTables::default();
        self.worlds.set_permissions(self.declared_permissions());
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
        let specs = self.runnable(&self.source(None), false);
        let mut found = command::suggest(&specs, &self.online_names(None), line);
        found.items.retain(|i| i != "@s" && i != "@p");
        found
    }
}
