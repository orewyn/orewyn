//! `players/stats/<uuid>.json`: the statistics of one player
//! ([ADR-0286](../../../docs/adr/ADR-0286-statistics-travel-with-the-player-data.md)).

use crate::model::statistics::Statistics;
use crate::storage::anvil::error::AnvilError;
use crate::storage::anvil::world::WorldFolder;
use crate::storage::file::{MAX_JSON, read_text_within, write_atomic};
use uuid::Uuid;

impl WorldFolder {
    fn stats_json(&self, uuid: Uuid) -> std::path::PathBuf {
        self.root().join(format!("players/stats/{uuid}.json"))
    }

    /// The statistics of a player; empty if the world has none or the file cannot
    /// be read, which is logged, as in vanilla.
    #[must_use]
    pub fn read_statistics(&self, uuid: Uuid) -> Statistics {
        let path = self.stats_json(uuid);
        let text = match read_text_within(&path, MAX_JSON) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Statistics::default(),
            Err(e) => {
                tracing::error!(
                    file.path = %path.display(),
                    exception.message = %e,
                    "statistics were not read"
                );
                return Statistics::default();
            }
        };
        match Statistics::from_json(&text) {
            Ok((statistics, dropped)) => {
                if !dropped.is_empty() {
                    tracing::warn!(
                        file.path = %path.display(),
                        "statistics of unknown types are left out: {dropped:?}"
                    );
                }
                statistics
            }
            Err(e) => {
                tracing::error!(
                    file.path = %path.display(),
                    exception.message = %e,
                    "statistics are not valid"
                );
                Statistics::default()
            }
        }
    }

    /// Writes the statistics of a player.
    ///
    /// # Errors
    ///
    /// The file cannot be written.
    pub fn write_statistics(
        &self,
        uuid: Uuid,
        statistics: &Statistics,
        data_version: i32,
    ) -> Result<(), AnvilError> {
        let path = self.stats_json(uuid);
        let dir = path.parent().unwrap_or(&path);
        std::fs::create_dir_all(dir).map_err(|e| AnvilError::io(dir, e))?;
        write_atomic(&path, statistics.to_json(data_version).as_bytes())
            .map_err(|e| AnvilError::io(&path, e))
    }
}
