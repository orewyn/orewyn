//! The backups of an instance: which paths they copy, and restoring one.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread::JoinHandle;

use anyhow::Context as _;

use crate::config::{BackupSettings, Cluster, Config};
use crate::instance::first_party;
use crate::model::backup::{BackupStore, Copying};
use crate::plugin::host::db::{Database, sqlite_file, sqlite_snapshot};
use crate::storage::anvil::SessionLock;
use crate::storage::backup::{self, BackupSource, Restored};

/// The name of the saved worlds of plugins in a backup. No world ID lacks a colon.
const SAVED: &str = "saved-worlds";
/// The name of the plugin database in a backup; a schema of its own follows a colon.
const DATABASE: &str = "database";
/// The name of the storage of a service instance in a backup.
const SERVICE: &str = "service";

/// The paths of the saved worlds of the config and of the folder of the saved worlds of
/// plugins. Worlds that share a save, or whose save is inside another's, are copied once.
// ponytail: only the built-in storages, whose `path` is a file or folder; a world can name no
// other yet. Upgrade path: decide it with the change that binds storage plugins (ADR i1165).
fn sources(config: &Config) -> Vec<BackupSource> {
    let mut paths: BTreeMap<PathBuf, Vec<String>> = BTreeMap::new();
    let mut add = |path: &str, what: &str| {
        let path = Path::new(path).components().collect();
        paths.entry(path).or_default().push(what.to_owned());
    };
    for world in &config.worlds.worlds {
        let built_in = world
            .storage
            .as_deref()
            .is_some_and(first_party::stores_files);
        if built_in && !world.read_only && !world.path.is_empty() {
            add(&world.path, &world.id);
        }
    }
    if !config.worlds.saved_folder.is_empty() {
        add(&config.worlds.saved_folder, SAVED);
    }
    let mut sources: Vec<BackupSource> = Vec::new();
    // Sorted, so a folder comes before what is inside it.
    for (path, worlds) in paths {
        match sources.iter_mut().find(|s| path.starts_with(&s.path)) {
            Some(outer) => outer.worlds.extend(worlds),
            None => sources.push(BackupSource {
                worlds,
                path,
                database: false,
            }),
        }
    }
    sources
}

/// The database file of a service instance, all that it keeps (`sqlite:storage` is its one
/// storage).
pub(in crate::instance) fn service_source(path: &Path) -> BackupSource {
    BackupSource {
        worlds: vec![SERVICE.to_owned()],
        path: path.to_owned(),
        database: true,
    }
}

/// Makes a backup, removes the ones over `backup.keep` and returns its name.
pub(in crate::instance) fn create(
    settings: &BackupSettings,
    sources: &[BackupSource],
) -> Result<String, String> {
    let name =
        backup::create(&settings.folder, sources, &sqlite_snapshot).map_err(|e| e.to_string())?;
    if let Err(e) = backup::prune(&settings.folder, settings.keep) {
        tracing::warn!(exception.message = %e, "old backups were not removed");
    }
    Ok(name)
}

/// The files of the plugin database: the one of a `sqlite:` URL, and `<schema>.db` beside it
/// for each schema.
// ponytail: MySQL and PostgreSQL have their own backup tools (#286).
fn databases(config: &Config, mut schemas: BTreeSet<String>) -> Vec<BackupSource> {
    let Some(file) = sqlite_file(&config.database.url) else {
        return Vec::new();
    };
    let namespaces = config.plugins.namespaces.values();
    schemas.extend(namespaces.map(|n| n.schema.clone()));
    // A schema of the config is not checked before its plugin loads: never a path.
    schemas.retain(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'));
    let source = |name: String, path: PathBuf| BackupSource {
        worlds: vec![name],
        path,
        database: true,
    };
    let beside = schemas.iter().map(|schema| {
        let path = file.with_file_name(format!("{schema}.db"));
        source(format!("{DATABASE}:{schema}"), path)
    });
    let main = source(DATABASE.to_owned(), file.clone());
    std::iter::once(main).chain(beside).collect()
}

#[derive(Debug)]
struct Store {
    config: Config,
    interval: u64,
    sources: Vec<BackupSource>,
    database: Option<Arc<Database>>,
}

impl Store {
    /// What a backup made now copies.
    fn all(&self) -> Vec<BackupSource> {
        let schemas = self.database.as_ref().map(|d| d.schemas());
        let mut all = self.sources.clone();
        all.extend(databases(&self.config, schemas.unwrap_or_default()));
        all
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

    fn is_empty(&self) -> bool {
        !self.all().iter().any(|s| s.path.exists())
    }

    fn interval(&self) -> u64 {
        self.interval
    }

    fn start(self: Arc<Self>) -> Result<Box<dyn Copying>, String> {
        let sources = self.all();
        // Here, on the tick thread, where nothing writes.
        backup::pin(&sources).map_err(|e| e.to_string())?;
        let copy = std::thread::Builder::new()
            .name("backup".to_owned())
            .spawn(move || create(&self.config.backup, &sources))
            .map_err(|e| e.to_string())?;
        Ok(Box::new(Thread(copy)))
    }

    fn list(&self) -> Result<Vec<String>, String> {
        backup::list(&self.config.backup.folder).map_err(|e| e.to_string())
    }
}

/// The backups of this config, with the database that its plugins use.
pub(crate) fn store(config: &Config, database: Option<Arc<Database>>) -> Arc<dyn BackupStore> {
    Arc::new(Store {
        config: config.clone(),
        interval: u64::from(config.backup.interval),
        sources: sources(config),
        database,
    })
}

/// The session locks of a source: a world folder has one, and so has each saved world.
fn locks(source: &BackupSource) -> Vec<PathBuf> {
    if !source.path.is_dir() {
        return Vec::new();
    }
    let folders = |path: &Path| {
        let entries = std::fs::read_dir(path).into_iter().flatten().flatten();
        entries
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect::<Vec<_>>()
    };
    let mut locks = vec![source.path.join("session.lock")];
    if source.worlds.iter().any(|w| w == SAVED) {
        let worlds = folders(&source.path);
        let worlds = worlds.iter().flat_map(|namespace| folders(namespace));
        locks.extend(worlds.map(|w| w.join("session.lock")));
    }
    locks
}

/// Puts what the backup `name` holds back. The instance must be stopped: the session lock of
/// each world folder is taken first, so a running one is refused. A world that is one file and
/// a database have no lock. On a service instance it is the storage of the service.
///
/// # Errors
///
/// No such backup, a world is in use, or a file cannot be moved or copied.
pub fn restore_backup(config: &Config, name: &str) -> anyhow::Result<Vec<Restored>> {
    // A service instance has no worlds or plugins, whatever its config says of them.
    let service = matches!(config.cluster, Cluster::Service { .. });
    let sources = if service {
        vec![service_source(&config.service.path)]
    } else {
        sources(config)
    };
    // Held until the end, so no instance opens a world meanwhile.
    let _locks = sources
        .iter()
        .flat_map(locks)
        .map(|path| SessionLock::acquire(&path))
        .collect::<Result<Vec<_>, _>>()?;
    let target = |id: &str| {
        if let Some(schema) = id.strip_prefix(DATABASE).filter(|_| !service) {
            let schema = schema.strip_prefix(':').map(str::to_owned);
            let all = databases(config, schema.into_iter().collect());
            let found = all.into_iter().find(|s| s.worlds.iter().any(|w| w == id));
            return found.map(|s| s.path);
        }
        let source = sources.iter().find(|s| s.worlds.iter().any(|w| w == id));
        source.map(|s| s.path.clone())
    };
    backup::restore(&config.backup.folder, name, target)
        .with_context(|| format!("restoring the backup `{name}`"))
}
