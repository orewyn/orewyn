//! The values that plugins store on players, online or not
//! ([ADR-0442](../../../../../../docs/adr/ADR-0442-data-that-plugins-store-on-players.md)).

use std::collections::BTreeSet;
use std::sync::Arc;

use orewyn_shared::world::plugin_data;
use uuid::Uuid;

use super::super::flight::Owner;
use super::super::share::Limit;
use super::super::{Op, Sender, Worlds, lock_err};
use crate::model::PlayerStore;

/// One value to store on a player, as it waits for the end of the tick.
#[derive(Debug)]
pub struct PlayerWrite {
    /// The player, online or not.
    pub player: Uuid,
    /// The plugin that asks.
    pub plugin: String,
    /// The key.
    pub key: String,
    /// The entry as asked; empty removes the key.
    pub entry: Vec<u8>,
}

/// What the values of players are read from, and who has no file yet.
#[derive(Clone, Default)]
pub struct Players {
    store: Option<Arc<dyn PlayerStore>>,
    online: BTreeSet<Uuid>,
}

impl std::fmt::Debug for Players {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Players")
            .field("online", &self.online)
            .finish_non_exhaustive()
    }
}

impl Worlds {
    /// Gives what the values of players are kept in.
    pub(crate) fn set_player_store(&self, store: Option<Arc<dyn PlayerStore>>) {
        if let Ok(mut players) = self.player_data.write() {
            players.store = store;
        }
    }

    /// Notes that a player is online, or no longer: an online player takes values before
    /// its first save.
    pub(crate) fn set_online(&self, player: Uuid, online: bool) {
        if let Ok(mut players) = self.player_data.write() {
            if online {
                players.online.insert(player);
            } else {
                players.online.remove(&player);
            }
        }
    }

    /// The values of a player and whether there is anything to write them to.
    fn player_values(&self, player: Uuid) -> Result<(Vec<u8>, bool), String> {
        let players = self.player_data.read().map_err(|_| lock_err())?;
        let store = players.store.as_ref().ok_or("players are not kept")?;
        // ponytail: reads the file of the player on each call, as statistics are; keep the
        // values of online players in memory when it shows.
        let saved = store.plugin_data(player)?;
        let known = saved.is_some() || players.online.contains(&player);
        Ok((saved.unwrap_or_default(), known))
    }

    /// The values of a player, online or not; empty when there are none.
    ///
    /// # Errors
    ///
    /// Players are not kept, or the data of the player cannot be read.
    pub fn player_plugin_data(&self, player: Uuid) -> Result<Vec<u8>, String> {
        let saved = self.player_values(player)?.0;
        Ok(self.flight.newest().over(&Owner::Player(player), saved))
    }

    /// Asks to set or remove one key of a player at the end of the tick.
    ///
    /// # Errors
    ///
    /// As [`plugin_data::checked`], a player who is offline and never was saved, or a limit
    /// that is passed.
    pub fn set_player_plugin_data(
        &self,
        by: &Sender<'_>,
        player: Uuid,
        key: &str,
        entry: &[u8],
    ) -> Result<(), String> {
        let (saved, known) = self.player_values(player)?;
        if !known {
            return Err("no player with this UUID has been here".to_owned());
        }
        let mut q = self.queue.lock().map_err(|_| lock_err())?;
        q.share.write_room(by.plugin, entry.len())?;
        let flight = self.flight.newest();
        let now = q.data.players.get(&player).cloned();
        let now = &now.unwrap_or_else(|| flight.over(&Owner::Player(player), saved));
        let value = plugin_data::checked(now, by.plugin, key, entry)?;
        let next = plugin_data::with(now, key, value)?;
        q.data.players.insert(player, next);
        q.share.record(by.plugin, Limit::Data, 1, entry.len());
        let write = PlayerWrite {
            player,
            plugin: by.plugin.to_owned(),
            key: key.to_owned(),
            entry: entry.to_vec(),
        };
        Self::push_locked(&mut q, by, Op::PlayerData(write));
        Ok(())
    }
}
