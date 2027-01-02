//! The view distance of each player: what plugins ask for one, within the configured limit and
//! the client's own setting
//! ([ADR-3738](../../../../docs/adr/ADR-3738-a-plugin-sets-one-player-s-view-distance.md)).

use std::collections::BTreeMap;

use crate::kernel::due::Held;
use crate::kernel::split::{Part, Split};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// The fewest chunks that a client can be given.
const LEAST: u32 = 2;

/// Only players who differ from the instance are here, so that a tick costs nothing for the
/// others.
#[derive(Debug, Default)]
pub(crate) struct Views {
    /// What each plugin asks for a player, oldest first: the last one holds.
    asked: BTreeMap<EntityId, Vec<(String, u32)>>,
    /// The chunks that a player is streamed, where that is not the instance's distance.
    other: BTreeMap<EntityId, u32>,
}

impl Views {
    /// The chunks around the player that it is streamed, if not the instance's distance.
    pub(crate) fn other(&self, player: EntityId) -> Option<u32> {
        self.other.get(&player).copied()
    }

    /// Whether every player has the instance's distance.
    pub(crate) fn all_alike(&self) -> bool {
        self.other.is_empty()
    }

    /// Forgets a player who left.
    pub(crate) fn forget(&mut self, player: EntityId) {
        self.asked.remove(&player);
        self.other.remove(&player);
    }

    /// Takes `plugin`'s ask for `player` away, and adds the new one.
    fn ask(&mut self, player: EntityId, plugin: &str, chunks: Option<u32>) {
        let all = self.asked.entry(player).or_default();
        all.retain(|(p, _)| p != plugin);
        all.extend(chunks.map(|c| (plugin.to_owned(), c)));
        if all.is_empty() {
            self.asked.remove(&player);
        }
    }

    pub(crate) fn split(&mut self, part: &Part) -> Self {
        Self {
            asked: self.asked.split(part),
            other: self.other.split(part),
        }
    }

    pub(crate) fn join(&mut self, part: Self) {
        self.asked.join(part.asked);
        self.other.join(part.other);
    }
}

impl State {
    /// The distance that the client is told: the ask within the limit, or the instance's.
    pub(crate) fn told_view(&self, player: EntityId) -> u32 {
        let asked = self.play.views.asked.get(&player).and_then(|a| a.last());
        asked.map_or(self.player_settings.view_distance, |(_, chunks)| {
            (*chunks).min(self.player_settings.view_distance_limit)
        })
    }

    /// Takes in what a player's view distance is made of, after one of them changed. A
    /// client's own setting of 0 is one that it never sent.
    pub(crate) fn settle_view(&mut self, player: EntityId) {
        let told = self.told_view(player);
        let own = self
            .worlds
            .with_row(player, |r| u32::from(r.info.view_distance));
        let now = match own {
            Some(own) if own > 0 => told.min(own.max(LEAST)),
            _ => told,
        };
        self.worlds.set_client(player, |r| r.view_distance = now);
        if now == self.player_settings.view_distance {
            self.play.views.other.remove(&player);
        } else {
            self.play.views.other.insert(player, now);
        }
    }

    /// Takes in what `plugin` asks for a player; `None` takes its ask back.
    pub(crate) fn ask_view(&mut self, player: EntityId, plugin: &str, chunks: Option<u32>) {
        let before = self.told_view(player);
        self.play.views.ask(player, plugin, chunks);
        self.settle_view(player);
        if self.told_view(player) != before {
            self.owe(player, Held::ViewDistance);
            self.tell_held(player, Held::ViewDistance);
        }
    }

    /// Takes back what a plugin that stops asked.
    pub(crate) fn drop_views_of(&mut self, plugin: &str) {
        let asked = self.play.views.asked.iter();
        let of_plugin: Vec<EntityId> = asked
            .filter(|(_, all)| all.iter().any(|(p, _)| p == plugin))
            .map(|(player, _)| *player)
            .collect();
        for player in of_plugin {
            self.ask_view(player, plugin, None);
        }
    }

    /// Settles every player again, after the instance's distance changed.
    pub(crate) fn settle_all_views(&mut self) {
        let players: Vec<EntityId> = self.clients.keys().copied().collect();
        for player in players {
            self.settle_view(player);
        }
    }
}
