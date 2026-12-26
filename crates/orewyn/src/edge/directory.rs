//! On a proxy, the player lists of its game instances, which the connections of each
//! one merge into their own ([ADR-0470](../../../../docs/adr/ADR-0470-one-player-list-for-a-proxy.md)).

use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use tokio::sync::watch;
use uuid::Uuid;

use crate::model::ListedPlayer;

/// The most entries kept for one game instance: more players than one can hold,
/// and a limit on what a link that names made-up ones costs the proxy.
const MAX_LISTED: usize = 10_000;

type Games = BTreeMap<String, BTreeMap<Uuid, ListedPlayer>>;

/// Who is listed on which game instance.
#[derive(Debug, Default)]
pub(crate) struct Directory {
    games: Mutex<Games>,
    changed: watch::Sender<()>,
}

impl Directory {
    fn games(&self) -> MutexGuard<'_, Games> {
        self.games.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn subscribe(&self) -> watch::Receiver<()> {
        self.changed.subscribe()
    }

    pub(crate) fn list(&self, game: &str, player: ListedPlayer) {
        let mut games = self.games();
        let listed = games.entry(game.to_owned()).or_default();
        if listed.len() >= MAX_LISTED && !listed.contains_key(&player.entry.uuid) {
            return;
        }
        listed.insert(player.entry.uuid, player);
        drop(games);
        self.changed.send_replace(());
    }

    pub(crate) fn unlist(&self, game: &str, uuid: Uuid) {
        if let Some(listed) = self.games().get_mut(game) {
            listed.remove(&uuid);
        }
        self.changed.send_replace(());
    }

    /// Forgets a game instance whose link ended.
    pub(crate) fn forget(&self, game: &str) {
        self.games().remove(game);
        self.changed.send_replace(());
    }

    /// The players of every game instance but `own`.
    pub(crate) fn elsewhere(&self, own: &str) -> BTreeMap<Uuid, ListedPlayer> {
        let games = self.games();
        let others = games.iter().filter(|(game, _)| *game != own);
        let players = others.flat_map(|(_, listed)| listed.clone());
        players.collect()
    }

    /// One of those.
    pub(crate) fn find_elsewhere(&self, own: &str, uuid: Uuid) -> Option<ListedPlayer> {
        let games = self.games();
        let mut others = games.iter().filter(|(game, _)| *game != own);
        others.find_map(|(_, listed)| listed.get(&uuid).cloned())
    }
}

#[cfg(test)]
mod tests;
