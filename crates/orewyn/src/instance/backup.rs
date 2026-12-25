//! The backups of an instance: which paths they copy, and restoring one.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread::JoinHandle;

use anyhow::{Context as _, bail};

use crate::config::Config;
use crate::instance::first_party;
use crate::model::backup::{BackupStore, Copying};
use crate::storage::anvil::SessionLock;
use crate::storage::backup::{self, BackupSource, Restored};

/// The paths of the saved worlds of the config. Worlds that share a save, or whose save is
/// inside another's, are copied once.
// ponytail: only the built-in storages, whose `path` is a file or folder, and only the worlds
// of the config. Upgrade path: a backup call in the storage contract (#286).
fn sources(config: &Config) -> Vec<BackupSource> {
    let mut paths: BTreeMap<PathBuf, Vec<String>> = BTreeMap::new();
    for world in &config.worlds.worlds {
        let built_in = world
            .storage
            .as_deref()
            .is_some_and(first_party::stores_files);
        if built_in && !world.read_only && !world.path.is_empty() {
            let path = Path::new(&world.path).components().collect();
            paths.entry(path).or_default().push(world.id.clone());
        }
    }
    let mut sources: Vec<BackupSource> = Vec::new();
    // Sorted, so a folder comes before what is inside it.
    for (path, worlds) in paths {
        match sources.iter_mut().find(|s| path.starts_with(&s.path)) {
            Some(outer) => outer.worlds.extend(worlds),
            None => sources.push(BackupSource { worlds, path }),
        }
    }
    sources
}

#[derive(Debug)]
struct Store {
    folder: PathBuf,
    keep: usize,
    interval: u64,
    sources: Vec<BackupSource>,
}

impl Store {
    fn create(&self) -> Result<String, String> {
        let name = backup::create(&self.folder, &self.sources).map_err(|e| e.to_string())?;
        if let Err(e) = backup::prune(&self.folder, self.keep) {
            tracing::warn!("old backups were not removed: {e}");
        }
        Ok(name)
    }
}

/// The thread that copies.
#[derive(Debug)]
struct Thread(JoinHandle<Result<String, String>>);

impl Copying for Thread {
    fn is_done(&self) -> bool {
        self.0.is_finished()
    }

    fn wait(self: Box<Self>) -> Result<String, String> {
        self.0
            .join()
            .unwrap_or_else(|_| Err("the copy stopped".to_owned()))
    }
}

impl BackupStore for Store {
    fn worlds(&self) -> Vec<String> {
        self.sources.iter().flat_map(|s| s.worlds.clone()).collect()
    }

    fn interval(&self) -> u64 {
        self.interval
    }

    fn start(self: Arc<Self>) -> Result<Box<dyn Copying>, String> {
        let copy = std::thread::Builder::new()
            .name("backup".to_owned())
            .spawn(move || self.create())
            .map_err(|e| e.to_string())?;
        Ok(Box::new(Thread(copy)))
    }

    fn list(&self) -> Result<Vec<String>, String> {
        backup::list(&self.folder).map_err(|e| e.to_string())
    }
}

/// The backups of this config.
pub(crate) fn store(config: &Config) -> Arc<dyn BackupStore> {
    Arc::new(Store {
        folder: config.backup.folder.clone(),
        keep: config.backup.keep,
        interval: u64::from(config.backup.interval),
        sources: sources(config),
    })
}

/// Puts the worlds of the backup `name` back. The instance must be stopped: the session lock
/// of each world folder is taken first, so a running one is refused. A world that is one file
/// has no lock.
///
/// # Errors
///
/// No such backup, a world is in use, or a file cannot be moved or copied.
pub fn restore_backup(config: &Config, name: &str) -> anyhow::Result<Vec<Restored>> {
    let sources = sources(config);
    if sources.is_empty() {
        bail!("the config has no saved world to restore");
    }
    // Held until the end, so no instance opens a world meanwhile.
    let _locks = sources
        .iter()
        .filter(|s| s.path.is_dir())
        .map(|s| SessionLock::acquire(&s.path.join("session.lock")))
        .collect::<Result<Vec<_>, _>>()?;
    let target = |id: &str| {
        let source = sources.iter().find(|s| s.worlds.iter().any(|w| w == id));
        source.map(|s| s.path.clone())
    };
    backup::restore(&config.backup.folder, name, target)
        .with_context(|| format!("restoring the backup `{name}`"))
}
