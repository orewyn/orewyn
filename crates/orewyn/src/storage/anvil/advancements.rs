//! `players/advancements/<uuid>.json`: the advancements of one player
//! ([ADR-0285](../../../docs/adr/ADR-0285-the-kernel-reports-deeds.md)).

use crate::storage::anvil::error::AnvilError;
use crate::storage::anvil::world::WorldFolder;
use crate::storage::file::{MAX_JSON, read_text_within, write_atomic};
use uuid::Uuid;

impl WorldFolder {
    fn advancements_json(&self, uuid: Uuid) -> std::path::PathBuf {
        self.root()
            .join(format!("players/advancements/{uuid}.json"))
    }

    /// The text of a player's advancement file, `None` if the world has none.
    ///
    /// # Errors
    ///
    /// The file exists and cannot be read.
    pub fn read_advancements(&self, uuid: Uuid) -> Result<Option<String>, AnvilError> {
        let path = self.advancements_json(uuid);
        match read_text_within(&path, MAX_JSON) {
            Ok(text) => Ok(Some(text)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(AnvilError::io(&path, e)),
        }
    }

    /// Writes a player's advancement file.
    ///
    /// # Errors
    ///
    /// The file cannot be written.
    pub fn write_advancements(&self, uuid: Uuid, json: &str) -> Result<(), AnvilError> {
        let path = self.advancements_json(uuid);
        let dir = path.parent().unwrap_or(&path);
        std::fs::create_dir_all(dir).map_err(|e| AnvilError::io(dir, e))?;
        write_atomic(&path, json.as_bytes()).map_err(|e| AnvilError::io(&path, e))
    }
}
