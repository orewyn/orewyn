//! The store of the kernel for held players: the bytes of the player file, as
//! the service holds them.

use std::sync::Arc;

use uuid::Uuid;

mod away;
mod progress;

use super::{PlayerHolds, lock};
use crate::config::Config;
use crate::model::item::ItemData;
use crate::model::statistics::Statistics;
use crate::model::{AwayEdit, PlayerStore, SavedPlayer};
use crate::storage::anvil::{
    PlayerData, ProgressFile, decode_player, encode_player, player_nbt, player_of_nbt,
    player_values, with_player_values, with_progress_text,
};

const NOT_HELD: &str = "the player is not held by this instance";

/// The longest player file that the service takes.
const MAX_DATA: usize = 3 * 1024 * 1024;

/// The players that are held, and how their files read.
#[derive(Clone)]
struct ClusterPlayers {
    holds: PlayerHolds,
    data_version: i32,
    items: Arc<ItemData>,
}

/// The store that the kernel has.
struct ClusterStore {
    players: ClusterPlayers,
    away: away::Changes,
}

impl PlayerHolds {
    /// The store of the kernel. A player that the service does not know yet
    /// starts with its local files, so that joining a cluster loses nothing.
    pub(in crate::instance) fn store(
        &self,
        config: &Config,
        items: &Arc<ItemData>,
    ) -> anyhow::Result<Arc<dyn PlayerStore>> {
        let world = crate::instance::player_store::saved_world(config);
        let folder = world.map(|w| crate::instance::player_store::player_folder(config, w));
        let table = Arc::clone(items);
        let data_version = crate::instance::first_party::data_version(&config.data_dir)?;
        let check = move |uuid, data: &mut Option<Vec<u8>>| {
            if let Some(folder) = &folder {
                if data.is_none() {
                    *data = folder.read_player_bytes(uuid).map_err(|e| e.to_string())?;
                }
                progress::seed(data, uuid, folder, data_version)?;
            }
            if let Some(data) = data {
                decode_player(data, uuid, &table.table).map_err(|e| e.to_string())?;
            }
            Ok(())
        };
        // Set once: an instance has one kernel.
        let _ = self.0.check.set(Box::new(check));
        let players = ClusterPlayers {
            holds: self.clone(),
            data_version,
            items: Arc::clone(items),
        };
        Ok(Arc::new(ClusterStore {
            away: away::Changes::start(players.clone(), &self.0.runtime),
            players,
        }))
    }
}

impl PlayerHolds {
    /// The data of a held player.
    fn held(&self, uuid: Uuid) -> Result<Option<Vec<u8>>, String> {
        let holds = lock(&self.0.holds);
        let hold = holds.get(&uuid).ok_or(NOT_HELD)?;
        Ok(hold.data.clone())
    }

    /// Replaces the data of a held player and sends it to the service.
    fn replace(
        &self,
        uuid: Uuid,
        change: impl FnOnce(Option<&[u8]>) -> Result<Vec<u8>, String>,
    ) -> Result<(), String> {
        let mut holds = lock(&self.0.holds);
        let hold = holds.get_mut(&uuid).ok_or(NOT_HELD)?;
        let data = change(hold.data.as_deref())?;
        if data.len() > MAX_DATA {
            return Err(format!("the player data is over {MAX_DATA} bytes"));
        }
        hold.data = Some(data);
        hold.version += 1;
        self.0.changed.notify_one();
        Ok(())
    }
}

impl PlayerStore for ClusterStore {
    fn edit_away(&self, uuid: Uuid, edit: AwayEdit) -> Result<(), String> {
        // A join that is admitted reads what this tick leaves.
        let held = lock(&self.players.holds.0.holds)
            .get(&uuid)
            .is_some_and(|h| !h.unused());
        if held {
            self.players.change_held(uuid, edit);
        } else {
            self.away.add(&self.players, uuid, edit);
        }
        Ok(())
    }

    fn flush(&self) {
        self.away.wait();
    }

    fn load(&self, uuid: Uuid) -> Result<Option<SavedPlayer>, String> {
        self.players.load(uuid)
    }

    fn statistics(&self, uuid: Uuid) -> Statistics {
        self.players.statistics(uuid)
    }

    fn save(&self, uuid: Uuid, player: &SavedPlayer) -> Result<(), String> {
        self.players.save(uuid, player)
    }

    fn nbt(&self, uuid: Uuid, player: &SavedPlayer) -> Result<Vec<u8>, String> {
        self.players.nbt(uuid, player)
    }

    fn set_nbt(&self, uuid: Uuid, nbt: &[u8]) -> Result<SavedPlayer, String> {
        self.players.set_nbt(uuid, nbt)
    }

    fn left(&self, uuid: Uuid) {
        self.players.left(uuid);
    }

    fn plugin_data(&self, uuid: Uuid) -> Result<Option<Vec<u8>>, String> {
        self.players.plugin_data(uuid)
    }

    fn set_plugin_data(&self, uuid: Uuid, values: &[u8]) -> Result<(), String> {
        self.players.set_plugin_data(uuid, values)
    }
}

impl ClusterPlayers {
    fn load(&self, uuid: Uuid) -> Result<Option<SavedPlayer>, String> {
        let mut holds = lock(&self.holds.0.holds);
        let hold = holds.get_mut(&uuid).ok_or(NOT_HELD)?;
        hold.coming = hold.coming.saturating_sub(1);
        hold.here = true;
        let Some(data) = &hold.data else {
            return Ok(None);
        };
        let data = decode_player(data, uuid, &self.items.table).map_err(|e| e.to_string())?;
        let statistics = progress::statistics(hold.data.as_deref(), uuid);
        Ok(data.and_then(|d| crate::instance::player_store::saved_player(d, statistics)))
    }

    fn statistics(&self, uuid: Uuid) -> Statistics {
        let data = self.holds.held(uuid).ok().flatten();
        progress::statistics(data.as_deref(), uuid)
    }

    fn save(&self, uuid: Uuid, player: &SavedPlayer) -> Result<(), String> {
        let data = PlayerData::of(player);
        let statistics = player.statistics.to_json(self.data_version);
        self.holds.replace(uuid, |before| {
            let file = encode_player(before, uuid, &data, self.data_version);
            file.and_then(|f| {
                with_progress_text(Some(&f), uuid, ProgressFile::Statistics, &statistics)
            })
            .map_err(|e| e.to_string())
        })
    }

    fn nbt(&self, uuid: Uuid, player: &SavedPlayer) -> Result<Vec<u8>, String> {
        let data = PlayerData::of(player);
        let before = self.holds.held(uuid)?;
        let nbt = player_nbt(before.as_deref(), uuid, &data, self.data_version);
        nbt.map_err(|e| e.to_string())
    }

    fn set_nbt(&self, uuid: Uuid, nbt: &[u8]) -> Result<SavedPlayer, String> {
        let (file, data) =
            player_of_nbt(nbt, uuid, &self.items.table).map_err(|e| e.to_string())?;
        let statistics = progress::statistics(Some(&file), uuid);
        let saved = crate::instance::player_store::saved_player(data, statistics)
            .ok_or("no such game type")?;
        self.holds.replace(uuid, |_| Ok(file))?;
        Ok(saved)
    }

    fn left(&self, uuid: Uuid) {
        if let Some(hold) = lock(&self.holds.0.holds).get_mut(&uuid) {
            hold.here = false;
        }
        self.holds.0.changed.notify_one();
    }

    fn plugin_data(&self, uuid: Uuid) -> Result<Option<Vec<u8>>, String> {
        let holds = lock(&self.holds.0.holds);
        let data = holds.get(&uuid).and_then(|h| h.data.as_deref());
        data.map(|d| player_values(d, uuid).map_err(|e| e.to_string()))
            .transpose()
    }

    fn set_plugin_data(&self, uuid: Uuid, values: &[u8]) -> Result<(), String> {
        self.holds.replace(uuid, |before| {
            let before = before.ok_or("the player has no data yet")?;
            with_player_values(before, uuid, values).map_err(|e| e.to_string())
        })
    }
}
