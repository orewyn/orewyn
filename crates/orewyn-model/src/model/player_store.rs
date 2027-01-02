//! The port to what keeps the players.

use uuid::Uuid;

use super::SavedPlayer;
use super::statistics::Statistics;

/// A change of the stored data of a player: gets its compound as network NBT, `None` for
/// one who never was here, and gives the compound to keep, if any.
pub type AwayEdit = Box<dyn FnOnce(Result<Option<Vec<u8>>, String>) -> Option<Vec<u8>> + Send>;

/// Where player data is kept.
pub trait PlayerStore: Send + Sync {
    /// The saved player, or `None` for one who is new.
    ///
    /// # Errors
    ///
    /// The data exists but cannot be read.
    fn load(&self, uuid: Uuid) -> Result<Option<SavedPlayer>, String>;

    /// The counters of a player that [`PlayerStore::load`] does not give, so that
    /// a player without player data keeps them. Empty when there are none.
    fn statistics(&self, uuid: Uuid) -> Statistics;

    /// Keeps a player.
    ///
    /// # Errors
    ///
    /// The data cannot be written.
    fn save(&self, uuid: Uuid, player: &SavedPlayer) -> Result<(), String>;

    /// The kernel has let go of a player who left, after its last writes. A
    /// store that other instances share gives the player up here.
    fn left(&self, _uuid: Uuid) {}

    /// The values that plugins stored on a player, as `orewyn_shared::world::plugin_data`
    /// writes them; `None` when nothing was ever kept of the player.
    ///
    /// # Errors
    ///
    /// The data exists but cannot be read.
    fn plugin_data(&self, uuid: Uuid) -> Result<Option<Vec<u8>>, String>;

    /// Keeps the values of a player who has data; empty removes them.
    ///
    /// # Errors
    ///
    /// The data cannot be written, or there is none of the player.
    fn set_plugin_data(&self, uuid: Uuid, data: &[u8]) -> Result<(), String>;

    /// A login of `uuid` was accepted: a store may read its data ahead of the join.
    fn coming(&self, _uuid: Uuid) {}

    /// The login of [`PlayerStore::coming`] ended before play.
    fn not_coming(&self, _uuid: Uuid) {}

    /// Waits until every write that was asked for is done or has failed, after
    /// trying once more what failed before. A store that writes at once has
    /// nothing to wait for.
    fn flush(&self) {}

    /// Asks again for the writes that failed, without waiting.
    fn retry(&self) {}

    /// The writes that failed since the last call, for a store that writes later.
    fn take_failures(&self) -> u64 {
        0
    }

    /// The players whose last write failed and is kept to be tried again.
    fn unwritten(&self) -> Vec<Uuid> {
        Vec::new()
    }

    /// The stored compound of a player who is away, as network NBT; `None` for one who
    /// never was here.
    ///
    /// # Errors
    ///
    /// The data cannot be read, or the store keeps none.
    fn stored_nbt(&self, _uuid: Uuid) -> Result<Option<Vec<u8>>, String> {
        Err("this store keeps no player data".to_owned())
    }

    /// Runs `edit` on the stored compound of a player who is away and keeps what it
    /// gives. A store may do this later, in the order asked; a load of the player then
    /// waits for it.
    ///
    /// # Errors
    ///
    /// What `edit` gave cannot be written, for a store that writes at once.
    fn edit_away(&self, uuid: Uuid, edit: AwayEdit) -> Result<(), String> {
        match edit(self.stored_nbt(uuid)) {
            Some(new) => self.set_nbt(uuid, &new).map(drop),
            None => Ok(()),
        }
    }

    /// The compound that keeping `player` would write, as network NBT: what Orewyn writes
    /// over every other key of the stored data.
    ///
    /// # Errors
    ///
    /// The stored data cannot be read, or the store keeps none.
    fn nbt(&self, _uuid: Uuid, _player: &SavedPlayer) -> Result<Vec<u8>, String> {
        Err("this store keeps no player data".to_owned())
    }

    /// The player that the compound of a player holds.
    ///
    /// # Errors
    ///
    /// No player can be read from it.
    fn read_nbt(&self, _uuid: Uuid, _nbt: &[u8]) -> Result<SavedPlayer, String> {
        Err("this store keeps no player data".to_owned())
    }

    /// Keeps the whole compound of a player and answers what it holds.
    ///
    /// # Errors
    ///
    /// The data cannot be written, or a player cannot be read from it.
    fn set_nbt(&self, _uuid: Uuid, _nbt: &[u8]) -> Result<SavedPlayer, String> {
        Err("this store keeps no player data".to_owned())
    }
}
