//! The `[backup]` table: copies of what is saved
//! ([ADR-0452](../../../docs/adr/ADR-0452-backups-copy-the-world-folders.md)).

use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::config::settings::{ConfigError, value};
use crate::config::worlds::WorldSettings;

/// The `[backup]` table as written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields, default)]
pub struct BackupFile {
    /// The folder that the backups are written into.
    pub folder: String,
    /// Ticks between two scheduled backups; 0 makes none.
    pub interval: u32,
    /// The most backups that are kept; the oldest go first.
    pub keep: u32,
}

impl Default for BackupFile {
    fn default() -> Self {
        Self {
            folder: "backups".to_owned(),
            interval: 0,
            keep: 10,
        }
    }
}

/// The backup settings, checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackupSettings {
    /// The folder of the backups.
    pub folder: PathBuf,
    /// Ticks between two scheduled backups; 0 makes none.
    pub interval: u32,
    /// The most backups that are kept.
    pub keep: usize,
}

impl Default for BackupSettings {
    fn default() -> Self {
        Self {
            folder: PathBuf::from("backups"),
            interval: 0,
            keep: 10,
        }
    }
}

/// The parts of a path, without the `.` ones.
fn parts(path: &Path) -> Vec<Component<'_>> {
    path.components()
        .filter(|c| !matches!(c, Component::CurDir))
        .collect()
}

/// A backup folder inside a world would copy itself, and a world inside the backup folder
/// could be removed as an old backup.
// ponytail: compares the paths as written, so a symlink or a mix of relative and absolute
// paths is not seen. Upgrade path: compare canonical paths once both exist.
pub(crate) fn settings(
    f: &BackupFile,
    worlds: &WorldSettings,
) -> Result<BackupSettings, ConfigError> {
    if f.keep == 0 {
        return Err(value("backup.keep", "keep at least 1".to_owned()));
    }
    let folder = PathBuf::from(&f.folder);
    let inner = parts(&folder);
    if inner.is_empty() {
        return Err(value(
            "backup.folder",
            "name a folder of its own".to_owned(),
        ));
    }
    let paths = worlds.worlds.iter().filter(|w| !w.path.is_empty());
    let paths = paths.map(|w| (format!("the `path` of `{}`", w.id), &w.path));
    let saved = ("`worlds.saved-folder`".to_owned(), &worlds.saved_folder);
    for (name, path) in paths.chain([saved]) {
        let path = parts(Path::new(path));
        if inner.starts_with(&path) || path.starts_with(&inner) {
            return Err(value(
                "backup.folder",
                format!("`{}` and {name} hold one another", f.folder),
            ));
        }
    }
    Ok(BackupSettings {
        folder,
        interval: f.interval,
        keep: f.keep as usize,
    })
}

#[cfg(test)]
mod tests {
    use crate::config::Config;

    #[test]
    fn a_backup_folder_in_a_world_or_around_one_is_refused() {
        for folder in ["world/backups", "./world", ".", "worlds/saved/backups"] {
            let text = format!(
                "[worlds.\"orewyn:world\"]\nstorage = \"vanilla:anvil\"\npath = \"world\"\n\
                 [backup]\nfolder = \"{folder}\""
            );
            let error = Config::from_toml(&text).expect_err(folder).to_string();
            assert!(error.contains("backup.folder"), "{error}");
        }
    }
}
