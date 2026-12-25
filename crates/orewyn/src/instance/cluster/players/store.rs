//! The store of the kernel for held players: the bytes of the player file, as
//! the service holds them.

use std::sync::Arc;

use uuid::Uuid;

use super::writer::Write;
use super::{PlayerHolds, lock};
use crate::config::Config;
use crate::model::item::ItemData;
use crate::model::statistics::Statistics;
use crate::model::{PlayerStore, SavedPlayer};
use crate::storage::anvil::{
    WorldFolder, decode_player, encode_player, player_values, with_player_values,
};

/// The longest player file that the service takes.
const MAX_DATA: usize = 3 * 1024 * 1024;

struct ClusterPlayers {
    holds: PlayerHolds,
    /// The folder of the default world, which still keeps the statistics.
    // ponytail: per instance until the service keeps them (#1095).
    local: Option<WorldFolder>,
    read_only: bool,
    data_version: i32,
    items: Arc<ItemData>,
}

impl PlayerHolds {
    /// The store of the kernel. A player that the service does not know yet
    /// starts with its local file, so that joining a cluster loses nothing.
    pub(in crate::instance) fn store(
        &self,
        config: &Config,
        items: &Arc<ItemData>,
    ) -> anyhow::Result<Arc<dyn PlayerStore>> {
        let world = crate::instance::player_store::saved_world(config);
        let local = world.map(|w| WorldFolder::new(&w.path));
        let (folder, table) = (local.clone(), Arc::clone(items));
        let check = move |uuid, data: &mut Option<Vec<u8>>| {
            if data.is_none()
                && let Some(folder) = &folder
            {
                *data = folder.read_player_bytes(uuid).map_err(|e| e.to_string())?;
            }
            if let Some(data) = data {
                decode_player(data, uuid, &table.table).map_err(|e| e.to_string())?;
            }
            Ok(())
        };
        // Set once: an instance has one kernel.
        let _ = self.0.check.set(Box::new(check));
        Ok(Arc::new(ClusterPlayers {
            holds: self.clone(),
            local,
            read_only: world.is_some_and(|w| w.read_only),
            data_version: crate::instance::first_party::data_version(&config.data_dir)?,
            items: Arc::clone(items),
        }))
    }
}

impl ClusterPlayers {
    /// Replaces the data of a held player and sends it to the service.
    fn replace(
        &self,
        uuid: Uuid,
        change: impl FnOnce(Option<&[u8]>) -> Result<Vec<u8>, String>,
    ) -> Result<(), String> {
        let mut holds = lock(&self.holds.0.holds);
        let hold = holds
            .get_mut(&uuid)
            .ok_or("the player is not held by this instance")?;
        let data = change(hold.data.as_deref())?;
        if data.len() > MAX_DATA {
            return Err(format!("the player data is over {MAX_DATA} bytes"));
        }
        let save = Write::Save {
            uuid,
            epoch: hold.epoch,
            data: data.clone(),
        };
        let queued = self.holds.0.writes.try_send(save);
        queued.map_err(|_| "too many writes to the cluster service wait")?;
        hold.data = Some(data);
        Ok(())
    }
}

impl PlayerStore for ClusterPlayers {
    fn load(&self, uuid: Uuid) -> Result<Option<SavedPlayer>, String> {
        let mut holds = lock(&self.holds.0.holds);
        let hold = holds
            .get_mut(&uuid)
            .ok_or("the player is not held by this instance")?;
        hold.coming = hold.coming.saturating_sub(1);
        hold.here = true;
        let Some(data) = &hold.data else {
            return Ok(None);
        };
        let data = decode_player(data, uuid, &self.items.table).map_err(|e| e.to_string())?;
        let statistics = self.statistics(uuid);
        Ok(data.and_then(|d| crate::instance::player_store::saved_player(d, statistics)))
    }

    fn statistics(&self, uuid: Uuid) -> Statistics {
        let local = self.local.as_ref();
        local.map(|f| f.read_statistics(uuid)).unwrap_or_default()
    }

    fn save(&self, uuid: Uuid, player: &SavedPlayer) -> Result<(), String> {
        let data = crate::instance::player_store::player_data(player);
        self.replace(uuid, |before| {
            encode_player(before, uuid, &data, self.data_version).map_err(|e| e.to_string())
        })?;
        match &self.local {
            Some(folder) if !self.read_only => folder
                .write_statistics(uuid, &player.statistics, self.data_version)
                .map_err(|e| e.to_string()),
            _ => Ok(()),
        }
    }

    fn left(&self, uuid: Uuid) {
        let mut holds = lock(&self.holds.0.holds);
        if let Some(hold) = holds.get_mut(&uuid) {
            hold.here = false;
        }
        self.holds.drop_unused(&mut holds, uuid);
    }

    fn plugin_data(&self, uuid: Uuid) -> Result<Option<Vec<u8>>, String> {
        let holds = lock(&self.holds.0.holds);
        let data = holds.get(&uuid).and_then(|h| h.data.as_deref());
        data.map(|d| player_values(d, uuid).map_err(|e| e.to_string()))
            .transpose()
    }

    fn set_plugin_data(&self, uuid: Uuid, values: &[u8]) -> Result<(), String> {
        self.replace(uuid, |before| {
            let before = before.ok_or("the player has no data yet")?;
            with_player_values(before, uuid, values).map_err(|e| e.to_string())
        })
    }
}
