//! Saved worlds on disk: the worlds that plugins create and that outlast a restart
//! ([ADR i0545](../../../../docs/adr/i0545-saved-worlds-record-themselves.md)).
//!
//! Each is a folder `<namespace>/<name>` under `worlds.saved-folder`: an Anvil world and, beside
//! it, the record that makes it a saved world.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use orewyn_shared::world::DimensionType;
use orewyn_shared::world::provider::WorldStorage;
use serde::{Deserialize, Serialize};

use crate::plugin::PluginId;

mod files;
use files::{RECORD, copy_files, real, remove};

/// How a saved world is made.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Record {
    /// Where a player appears.
    pub spawn: [f64; 3],
    /// The generator of its new chunks; `None` leaves them empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub generator: Option<String>,
    /// The seed for the generator.
    pub seed: i64,
}

/// The folder of saved worlds, and what they are stored with.
pub struct SavedWorlds {
    folder: PathBuf,
    /// `worlds.max-saved`.
    pub max: usize,
    /// The storage of each.
    pub storage: Arc<dyn WorldStorage>,
    /// Their dimension type.
    pub dimension: DimensionType,
    /// Whether the folder is written: a replay writes nothing.
    writes: bool,
    /// The saved worlds, read at the start and kept in step, so that a replay lists what it
    /// made without writing it.
    worlds: BTreeMap<String, Record>,
}

/// Whether `id` names a saved world: a world ID outside `minecraft` whose name does not nest,
/// so that one world's folder is never inside another's.
#[must_use]
pub fn valid_saved_id(id: &str) -> bool {
    // A plugin ID has the rules of a world ID.
    id.parse::<PluginId>().is_ok() && !id.contains('/') && !id.starts_with("minecraft:")
}

impl SavedWorlds {
    /// The saved worlds that `folder` holds. A folder that is, holds or is inside one of
    /// `taken`, the paths of the config's worlds and templates, is never one: deleting it
    /// would delete theirs.
    #[must_use]
    pub fn open(
        folder: PathBuf,
        max: usize,
        storage: Arc<dyn WorldStorage>,
        dimension: DimensionType,
        writes: bool,
        taken: &[PathBuf],
    ) -> Self {
        let mut saved = Self {
            folder,
            max,
            storage,
            dimension,
            writes,
            worlds: BTreeMap::new(),
        };
        let taken: Vec<PathBuf> = taken.iter().map(|p| real(p)).collect();
        for id in saved.scan() {
            let Ok(dir) = saved.dir(&id).map(|d| real(&d)) else {
                continue;
            };
            if taken
                .iter()
                .any(|t| t.starts_with(&dir) || dir.starts_with(t))
            {
                tracing::warn!(
                    world = id,
                    "not listed: its folder is used by the config too"
                );
                continue;
            }
            match saved.read(&id) {
                Ok(record) => {
                    saved.worlds.insert(id, record);
                }
                Err(why) => tracing::warn!(world = id, "not listed: {why}"),
            }
        }
        saved
    }

    /// The folder of a world.
    ///
    /// # Errors
    ///
    /// The ID cannot name a saved world.
    pub fn dir(&self, id: &str) -> Result<PathBuf, String> {
        id.split_once(':')
            .filter(|_| valid_saved_id(id))
            .map(|(namespace, name)| self.folder.join(namespace).join(name))
            .ok_or_else(|| format!("`{id}` is not an ID of a saved world"))
    }

    /// The IDs of the saved worlds.
    #[must_use]
    pub fn ids(&self) -> BTreeSet<String> {
        self.worlds.keys().cloned().collect()
    }

    /// The folders with a record.
    fn scan(&self) -> Vec<String> {
        let names = |dir: &Path| {
            std::fs::read_dir(dir)
                .into_iter()
                .flatten()
                .flatten()
                .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
                .filter_map(|e| e.file_name().into_string().ok())
                .collect::<Vec<_>>()
        };
        let mut ids = Vec::new();
        for namespace in names(&self.folder) {
            let dir = self.folder.join(&namespace);
            for name in names(&dir) {
                let id = format!("{namespace}:{name}");
                if valid_saved_id(&id) && dir.join(&name).join(RECORD).is_file() {
                    ids.push(id);
                }
            }
        }
        ids
    }

    fn read(&self, id: &str) -> Result<Record, String> {
        let path = self.dir(id)?.join(RECORD);
        let text = std::fs::read_to_string(&path)
            .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        toml::from_str(&text).map_err(|e| format!("{} is not a record: {e}", path.display()))
    }

    /// The record of a world.
    ///
    /// # Errors
    ///
    /// There is no such world.
    pub fn record(&self, id: &str) -> Result<Record, String> {
        let record = self.worlds.get(id).cloned();
        record.ok_or_else(|| format!("`{id}` is not a saved world"))
    }

    /// Makes the folder of a new world, which must hold nothing yet.
    ///
    /// # Errors
    ///
    /// The folder holds files, or cannot be made.
    pub fn claim(&self, id: &str) -> Result<PathBuf, String> {
        let dir = self.dir(id)?;
        if !self.writes {
            return Ok(dir);
        }
        let empty = match std::fs::read_dir(&dir) {
            Ok(mut entries) => entries.next().is_none(),
            Err(_) => !dir.exists(),
        };
        if !empty {
            return Err(format!("{} holds files already", dir.display()));
        }
        std::fs::create_dir_all(&dir).map_err(|e| format!("cannot make {}: {e}", dir.display()))?;
        Ok(dir)
    }

    /// Removes a folder that [`SavedWorlds::claim`] made and that did not become a world.
    pub fn abandon(&self, id: &str) {
        if self.writes
            && let Ok(dir) = self.dir(id)
        {
            let _ = std::fs::remove_dir_all(dir);
        }
    }

    /// Records a new world, which lists it.
    ///
    /// # Errors
    ///
    /// The file cannot be written.
    pub fn add(&mut self, id: &str, record: Record) -> Result<(), String> {
        if self.writes {
            let path = self.dir(id)?.join(RECORD);
            let text = toml::to_string(&record).map_err(|e| e.to_string())?;
            std::fs::write(&path, text)
                .map_err(|e| format!("cannot write {}: {e}", path.display()))?;
        }
        self.worlds.insert(id.to_owned(), record);
        Ok(())
    }

    /// Copies the files of `source` to the new world `target`. The record comes last, so a
    /// copy that stops part way is not listed.
    ///
    /// # Errors
    ///
    /// `source` is no saved world, `target` holds files, or a file cannot be copied.
    pub fn copy(&mut self, source: &str, target: &str) -> Result<(), String> {
        let record = self.record(source)?;
        let from = self.dir(source)?;
        let to = self.claim(target)?;
        let copied = if self.writes {
            copy_files(&from, &to)
        } else {
            Ok(())
        };
        let done = copied.and_then(|()| self.add(target, record));
        if done.is_err() {
            self.abandon(target);
        }
        done
    }

    /// Deletes a saved world and every file of its folder. The record goes last, so a delete
    /// that stops part way can be asked again.
    ///
    /// # Errors
    ///
    /// It is no saved world, or a file cannot be removed.
    pub fn delete(&mut self, id: &str) -> Result<(), String> {
        self.record(id)?;
        if self.writes {
            let dir = self.dir(id)?;
            remove(&dir).map_err(|e| format!("cannot delete {}: {e}", dir.display()))?;
        }
        self.worlds.remove(id);
        Ok(())
    }
}
