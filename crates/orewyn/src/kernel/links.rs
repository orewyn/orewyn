//! The links of the pause menu that plugins set for one player or for
//! everyone
//! ([ADR-0381](../../../docs/adr/ADR-0381-plugins-set-server-links.md)).

use std::collections::BTreeMap;

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::PlayerCommand;

/// Links as label and URL.
pub(crate) type Links = Vec<(String, String)>;

/// What each plugin set, in the order of the last call of each.
type Layer = Vec<(String, Links)>;

/// The links that plugins set. A player's own win over everyone's, and in
/// each the last call wins; without any, the client shows those of the config.
#[derive(Debug, Default)]
pub(crate) struct PluginLinks {
    everyone: Layer,
    players: BTreeMap<EntityId, Layer>,
}

impl PluginLinks {
    fn of(&self, player: EntityId) -> Option<&Links> {
        let own = self.players.get(&player).and_then(|l| l.last());
        own.or_else(|| self.everyone.last()).map(|(_, links)| links)
    }

    pub(crate) fn forget(&mut self, player: EntityId) {
        self.players.remove(&player);
    }
}

fn put(layer: &mut Layer, plugin: &str, links: Option<Links>) {
    layer.retain(|(p, _)| p != plugin);
    if let Some(links) = links {
        layer.push((plugin.to_owned(), links));
    }
}

impl State {
    /// Applies what a plugin asked for; `None` takes its links away.
    pub(crate) fn apply_links(
        &mut self,
        plugin: &str,
        player: Option<EntityId>,
        links: Option<Links>,
    ) {
        if !self.plugin_runs(plugin) {
            return;
        }
        match player {
            Some(player) if self.clients.contains_key(&player) => {
                self.change_links(vec![player], |all| {
                    put(all.players.entry(player).or_default(), plugin, links);
                });
            }
            // The player left in the meantime.
            Some(_) => {}
            None => {
                let players = self.clients.keys().copied().collect();
                self.change_links(players, |all| put(&mut all.everyone, plugin, links));
            }
        }
    }

    /// Takes away the links of a plugin that stops running.
    pub(crate) fn drop_links(&mut self, plugin: &str) {
        let players = self.clients.keys().copied().collect();
        self.change_links(players, |all| {
            put(&mut all.everyone, plugin, None);
            for layer in all.players.values_mut() {
                put(layer, plugin, None);
            }
        });
    }

    /// The links that plugins set for a player; `None`: the config's.
    pub(crate) fn links_of(&self, player: EntityId) -> Option<Links> {
        self.offered.links.of(player).cloned()
    }

    /// Shows a player who joins the links that are set for everyone.
    pub(crate) fn join_links(&mut self, player: EntityId) {
        if let Some(links) = self.offered.links.of(player).cloned() {
            self.send_command(player, PlayerCommand::ServerLinks(Some(links)));
        }
    }

    /// Changes what is set, and tells those of `players` who now see other links.
    fn change_links(&mut self, players: Vec<EntityId>, change: impl FnOnce(&mut PluginLinks)) {
        let before: Vec<Option<Links>> = players
            .iter()
            .map(|p| self.offered.links.of(*p).cloned())
            .collect();
        change(&mut self.offered.links);
        for (player, before) in players.into_iter().zip(before) {
            let now = self.offered.links.of(player).cloned();
            if now != before {
                self.send_command(player, PlayerCommand::ServerLinks(now));
            }
        }
    }
}
