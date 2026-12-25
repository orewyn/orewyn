//! Where the advancement files of the players are.

use uuid::Uuid;

use crate::config::Config;
use crate::storage::anvil::WorldFolder;

/// The advancement file of each player, as text.
pub(in crate::instance) trait AdvancementFiles: Send + Sync {
    /// The file of a player, or `None` for one without.
    ///
    /// # Errors
    ///
    /// The file exists but cannot be read.
    fn read(&self, uuid: Uuid) -> Result<Option<String>, String>;

    /// Keeps the file of a player.
    ///
    /// # Errors
    ///
    /// The file cannot be written.
    fn write(&self, uuid: Uuid, json: &str) -> Result<(), String>;
}

struct Local {
    folder: WorldFolder,
    read_only: bool,
}

impl AdvancementFiles for Local {
    fn read(&self, uuid: Uuid) -> Result<Option<String>, String> {
        let text = self.folder.read_advancements(uuid);
        text.map_err(|e| e.to_string())
    }

    fn write(&self, uuid: Uuid, json: &str) -> Result<(), String> {
        if self.read_only {
            return Ok(());
        }
        let kept = self.folder.write_advancements(uuid, json);
        kept.map_err(|e| e.to_string())
    }
}

/// The files in the folder of the default world, if it keeps players.
pub(super) fn local(config: &Config) -> Option<Box<dyn AdvancementFiles>> {
    let world = crate::instance::player_store::saved_world(config)?;
    Some(Box::new(Local {
        folder: WorldFolder::new(&world.path),
        read_only: world.read_only,
    }))
}
