//! On a proxy, the player lists of its game instances, which the connections of each
//! one merge into their own ([ADR-0470](../../../../docs/adr/ADR-0470-one-player-list-for-a-proxy.md)).

use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::Serialize;
use tokio::sync::watch;
use uuid::Uuid;

use crate::model::ListedPlayer;

/// The most entries kept for one game instance: more players than one can hold,
/// and a limit on what a link that names made-up ones costs the proxy.
pub(super) const MAX_LISTED: usize = 10_000;

/// The most bytes of one player's entry. An honest one, with a signed skin, is
/// under 4 KiB ([ADR-0634](../../../../docs/adr/ADR-0634-a-proxy-bounds-its-player-entries.md)).
pub(super) const MAX_ENTRY_BYTES: usize = 16 * 1024;

/// Whether a proxy keeps an entry of this size, as written on the link.
pub(super) fn fits(entry: &impl Serialize) -> bool {
    rmp_serde::to_vec_named(entry).is_ok_and(|bytes| bytes.len() <= MAX_ENTRY_BYTES)
}

type Games = BTreeMap<String, BTreeMap<Uuid, ListedPlayer>>;

/// Who is listed on which game instance.
#[derive(Debug, Default)]
pub struct Directory {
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

    /// Takes in an entry. One over [`MAX_ENTRY_BYTES`], or past [`MAX_LISTED`], is left out.
    pub fn list(&self, game: &str, player: ListedPlayer) {
        if !fits(&player) {
            return;
        }
        let mut games = self.games();
        let listed = games.entry(game.to_owned()).or_default();
        if listed.len() >= MAX_LISTED && !listed.contains_key(&player.entry.uuid) {
            return;
        }
        listed.insert(player.entry.uuid, player);
        drop(games);
        self.changed.send_replace(());
    }

    /// Takes a player out of the list of a game instance.
    pub fn unlist(&self, game: &str, uuid: Uuid) {
        if let Some(listed) = self.games().get_mut(game) {
            listed.remove(&uuid);
        }
        self.changed.send_replace(());
    }

    /// Forgets a game instance whose link ended.
    pub fn forget(&self, game: &str) {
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
