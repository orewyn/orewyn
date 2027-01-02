//! The stores of players, command storage and saved structures that read as the save does and write nothing.

use std::collections::BTreeMap;
use std::sync::Arc;

use uuid::Uuid;

use crate::kernel::PlayerSettings;
use crate::model::statistics::Statistics;
use crate::model::{AwayEdit, CommandStore, PlayerStore, SavedPlayer};

/// A player store that drops what it is told to keep. In a replay, the recording holds
/// the answers of calls on players who are away.
struct DetachedPlayers(Arc<dyn PlayerStore>, bool);

impl PlayerStore for DetachedPlayers {
    fn load(&self, uuid: Uuid) -> Result<Option<SavedPlayer>, String> {
        self.0.load(uuid)
    }

    fn statistics(&self, uuid: Uuid) -> Statistics {
        self.0.statistics(uuid)
    }

    fn save(&self, _uuid: Uuid, _player: &SavedPlayer) -> Result<(), String> {
        Ok(())
    }

    fn nbt(&self, uuid: Uuid, player: &SavedPlayer) -> Result<Vec<u8>, String> {
        self.0.nbt(uuid, player)
    }

    fn read_nbt(&self, uuid: Uuid, nbt: &[u8]) -> Result<SavedPlayer, String> {
        self.0.read_nbt(uuid, nbt)
    }

    fn set_nbt(&self, uuid: Uuid, nbt: &[u8]) -> Result<SavedPlayer, String> {
        self.0.read_nbt(uuid, nbt)
    }

    fn stored_nbt(&self, uuid: Uuid) -> Result<Option<Vec<u8>>, String> {
        self.0.stored_nbt(uuid)
    }

    fn edit_away(&self, uuid: Uuid, edit: AwayEdit) -> Result<(), String> {
        if self.1 || edit(self.stored_nbt(uuid)).is_none() {
            return Ok(());
        }
        Err("the world is read-only".to_owned())
    }

    fn plugin_data(&self, uuid: Uuid) -> Result<Option<Vec<u8>>, String> {
        self.0.plugin_data(uuid)
    }

    fn set_plugin_data(&self, _uuid: Uuid, _data: &[u8]) -> Result<(), String> {
        Ok(())
    }
}

/// `inner`, writing nothing.
pub(crate) fn players(inner: Arc<dyn PlayerStore>) -> Arc<dyn PlayerStore> {
    Arc::new(DetachedPlayers(inner, false))
}

/// `inner` in a replay.
fn replayed(inner: Arc<dyn PlayerStore>) -> Arc<dyn PlayerStore> {
    Arc::new(DetachedPlayers(inner, true))
}

/// Command storage that reads as the save does, and writes nothing.
#[derive(Debug)]
struct DetachedStorage(Arc<dyn CommandStore>);

impl CommandStore for DetachedStorage {
    fn load(&self, namespace: &str) -> Result<BTreeMap<String, Vec<u8>>, String> {
        self.0.load(namespace)
    }

    fn save(&self, _namespace: &str, _storages: &BTreeMap<String, Vec<u8>>) -> Result<(), String> {
        Ok(())
    }
}

/// `inner`, writing nothing.
fn command_storage(inner: Arc<dyn CommandStore>) -> Arc<dyn CommandStore> {
    Arc::new(DetachedStorage(inner))
}

/// Makes every store of `settings` write nothing.
pub(crate) fn stores(settings: &mut PlayerSettings) {
    settings.store = settings.store.take().map(replayed);
    settings.maps = settings.maps.take().map(super::maps);
    settings.command_storage = settings.command_storage.take().map(command_storage);
    // A replay starts with the scoreboard of the save and keeps none.
    settings.scoreboard = None;
    if let Some(tests) = &settings.tests {
        tests.detach();
    }
}
