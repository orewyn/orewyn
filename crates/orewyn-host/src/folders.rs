//! Writes the default files of each plugin into its folder and reads the
//! folder ([ADR-0219](../../../docs/adr/ADR-0219-a-folder-for-each-plugin.md)).
//!
//! The folder is `<plugins.dir>/<namespace>.<name>/`. A file that is there is
//! never written again. Symbolic links inside a folder are not followed.

use std::collections::BTreeMap;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::kernel::PluginFolder;
use crate::plugin::{Manifest, PluginId, valid_file_path};

use crate::plugin::host::error::BootError;

/// The most files that one folder gives its plugin.
pub(crate) const MAX_FILES: usize = 64;
/// The most bytes of all the files of one folder.
pub(crate) const MAX_BYTES: u64 = 8 << 20;

fn refused(path: &Path, reason: &dyn std::fmt::Display) -> BootError {
    BootError::Folder {
        path: path.display().to_string(),
        reason: reason.to_string(),
    }
}

/// The folders of `ids` and of their parents, by plugin ID.
pub(crate) fn load<'a>(
    dir: &Path,
    manifests: &[Arc<Manifest>],
    ids: impl IntoIterator<Item = &'a PluginId>,
) -> Result<BTreeMap<String, PluginFolder>, BootError> {
    let mut out = BTreeMap::new();
    for id in ids {
        let mut next = Some(id.clone());
        while let Some(id) = next {
            next = id.parent();
            if out.contains_key(id.as_str()) {
                continue;
            }
            let folder = dir.join(id.folder());
            let manifest = manifests.iter().find(|m| m.id == id).map(|m| &**m);
            let defaults = defaults(&folder, manifest);
            for (path, text) in &defaults {
                write_default(&folder.join(path), text);
            }
            let mut read_folder = PluginFolder {
                files: read(&folder)?,
                ..PluginFolder::default()
            };
            // A default that could not be written still applies.
            for (path, text) in defaults {
                read_folder
                    .files
                    .entry(path.clone())
                    .or_insert_with(|| text.clone().into_bytes());
            }
            let name = crate::config::settings_file(|n| read_folder.files.contains_key(n))
                .map_err(|e| refused(&folder, &e))?;
            if let Some((name, bytes)) = name.and_then(|n| read_folder.files.get_key_value(n)) {
                let file = folder.join(name);
                let text = std::str::from_utf8(bytes).map_err(|e| refused(&file, &e))?;
                read_folder.values =
                    crate::config::plugin_values(name, text).map_err(|e| refused(&file, &e))?;
            }
            out.insert(id.to_string(), read_folder);
        }
    }
    Ok(out)
}

/// The default files of a plugin that apply to `folder`. An admin who has the
/// settings in one format gets no default of them in another.
fn defaults<'a>(folder: &Path, manifest: Option<&'a Manifest>) -> Vec<(&'a String, &'a String)> {
    let settings = crate::config::SETTINGS_FILES;
    let theirs = settings
        .map(|name| std::fs::symlink_metadata(folder.join(name)).is_ok_and(|m| m.is_file()));
    manifest
        .into_iter()
        .flat_map(|m| &m.files)
        .filter(|(path, _)| {
            !settings.contains(&path.as_str())
                || settings
                    .iter()
                    .zip(theirs)
                    .all(|(name, there)| !there || name == path)
        })
        .collect()
}

/// The digest of every file, by `<folder>/<path>`, for the replay header.
pub(crate) fn digests(folders: &BTreeMap<String, PluginFolder>) -> BTreeMap<String, u64> {
    folders
        .iter()
        .flat_map(|(id, f)| {
            let folder = id.replace([':', '/'], ".");
            f.files.iter().map(move |(path, bytes)| {
                (format!("{folder}/{path}"), crate::model::hash_bytes(bytes))
            })
        })
        .collect()
}

/// Writes a default file if there is none. A folder that cannot be written,
/// such as one on a read-only mount, is logged; the default applies from memory.
fn write_default(path: &Path, text: &str) {
    let write = || -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut file = std::fs::File::create_new(path)?;
        std::io::Write::write_all(&mut file, text.as_bytes())
    };
    match write() {
        Ok(()) => tracing::info!(file.path = %path.display(), "wrote a default plugin file"),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
        Err(e) => {
            tracing::warn!(
                file.path = %path.display(),
                exception.message = %e,
                "cannot write a default plugin file"
            );
        }
    }
}

/// Every file under `folder`; a folder that is not there holds none.
///
/// # Errors
///
/// A folder or a file of it cannot be read.
pub fn read(folder: &Path) -> Result<BTreeMap<String, Vec<u8>>, BootError> {
    let mut out = BTreeMap::new();
    let mut left = MAX_BYTES;
    let mut pending: Vec<(PathBuf, String)> = vec![(folder.to_path_buf(), String::new())];
    while let Some((dir, prefix)) = pending.pop() {
        let entries = match std::fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(refused(&dir, &e)),
        };
        for entry in entries {
            let entry = entry.map_err(|e| refused(&dir, &e))?;
            let path = entry.path();
            let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
            let kind = entry.file_type().map_err(|e| refused(&path, &e))?;
            if !valid_file_path(&name) || kind.is_symlink() {
                tracing::warn!(
                    file.path = %path.display(),
                    "not a plugin file (a link, or a name that is not allowed); skipped"
                );
            } else if kind.is_dir() {
                pending.push((path, format!("{name}/")));
            } else if kind.is_file() {
                if out.len() == MAX_FILES {
                    return Err(refused(
                        folder,
                        &format!("holds more than {MAX_FILES} files"),
                    ));
                }
                let bytes = read_capped(&path, left).map_err(|e| refused(&path, &e))?;
                left -= bytes.len() as u64;
                out.insert(name, bytes);
            }
        }
    }
    Ok(out)
}

fn read_capped(path: &Path, max: u64) -> std::io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)?
        .take(max + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > max {
        return Err(std::io::Error::other(format!(
            "the folder holds more than {MAX_BYTES} bytes"
        )));
    }
    Ok(bytes)
}
