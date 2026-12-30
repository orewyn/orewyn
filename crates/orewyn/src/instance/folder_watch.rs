//! Watches the plugin folders while the instance runs: it gives the kernel what
//! an admin edited and writes the keys that plugins added
//! ([ADR-0373](../../../../docs/adr/ADR-0373-nested-settings-and-changes.md)).

use crate::clock;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use tokio_util::sync::CancellationToken;

use crate::kernel::{FolderWrite, Worlds};
use crate::model::{EdgeLink, FolderChange};

/// How often the folders are read.
const EVERY: Duration = Duration::from_secs(1);

type Files = BTreeMap<String, Vec<u8>>;

/// What the disk held when it was last read, by plugin ID.
struct Watch {
    dir: PathBuf,
    worlds: Arc<Worlds>,
    link: EdgeLink,
    seen: BTreeMap<String, Files>,
}

/// Runs until `stop` is cancelled, and writes what is left then.
// ponytail: every folder is read each second, at most 8 MiB each; watch the
// file system's notifications when that shows in a profile.
pub(crate) fn start(
    dir: &Path,
    worlds: Arc<Worlds>,
    link: EdgeLink,
    stop: CancellationToken,
) -> impl Future<Output = ()> + Send + 'static + use<> {
    worlds.save_folder_writes();
    let mut watch = Watch {
        dir: dir.to_path_buf(),
        worlds,
        link,
        seen: BTreeMap::new(),
    };
    // What the plugins got at the start is the baseline.
    watch.look();
    async move {
        loop {
            let stopped = tokio::select! {
                () = clock::sleep(EVERY) => false,
                () = stop.cancelled() => true,
            };
            // The disk is read off the runtime's threads.
            let Ok(back) = tokio::task::spawn_blocking(move || {
                watch.look();
                watch
            })
            .await
            else {
                return;
            };
            watch = back;
            if stopped {
                return;
            }
        }
    }
}

impl Watch {
    fn look(&mut self) {
        for write in self.worlds.take_folder_writes() {
            save(&self.dir, &write);
        }
        for plugin in self.worlds.folder_owners() {
            let folder = self.dir.join(plugin.replace([':', '/'], "."));
            let now = match crate::plugin::host::folders::read(&folder) {
                Ok(now) => now,
                Err(e) => {
                    tracing::warn!(
                        plugin.id = %plugin,
                        exception.message = %e,
                        "cannot read the folder again"
                    );
                    continue;
                }
            };
            let Some(before) = self.seen.get(&plugin) else {
                self.seen.insert(plugin, now);
                continue;
            };
            if *before == now {
                continue;
            }
            let change = change(&plugin, before, &now);
            // A full queue keeps the old baseline, so the next look tries again.
            if change.files.is_empty() || self.link.folder(change) {
                self.seen.insert(plugin, now);
            }
        }
    }
}

/// What differs. A settings file that is not valid, or a folder with two of
/// them, is left out, so the plugin keeps what it had.
fn change(plugin: &str, before: &Files, now: &Files) -> FolderChange {
    let mut files: BTreeMap<String, Option<Vec<u8>>> = now
        .iter()
        .filter(|(path, bytes)| before.get(*path) != Some(bytes))
        .map(|(path, bytes)| (path.clone(), Some(bytes.clone())))
        .chain(
            before
                .keys()
                .filter(|path| !now.contains_key(*path))
                .map(|path| (path.clone(), None)),
        )
        .collect();
    let mut values = None;
    let settings = crate::config::SETTINGS_FILES;
    if settings.iter().any(|name| files.contains_key(*name)) {
        match values_of(now) {
            Ok(read) => {
                values = Some(read);
                // Both, so that a file that was left out before is there now.
                for name in settings {
                    if before.contains_key(name) || now.contains_key(name) {
                        files.insert(name.to_owned(), now.get(name).cloned());
                    }
                }
            }
            Err(e) => {
                tracing::warn!(
                    plugin.id = %plugin,
                    exception.message = %e,
                    "the settings file is not valid and was not applied"
                );
                for name in settings {
                    files.remove(name);
                }
            }
        }
    }
    FolderChange {
        plugin: plugin.to_owned(),
        files,
        values,
    }
}

/// The values of the settings file of `files`; none without one.
fn values_of(files: &Files) -> Result<BTreeMap<String, String>, String> {
    let name = crate::config::settings_file(|name| files.contains_key(name))?;
    let Some((name, bytes)) = name.and_then(|name| files.get_key_value(name)) else {
        return Ok(BTreeMap::new());
    };
    let told = |e: String| format!("{name}: {e}");
    let text = std::str::from_utf8(bytes).map_err(|e| told(e.to_string()))?;
    let values = crate::config::plugin_values(name, text).map_err(told)?;
    let tree = crate::config::plugin_tree(name, text).map_err(told)?;
    crate::instance::redact::protect_settings(&tree);
    Ok(values)
}

/// Adds the key to the file as it is on disk now, so what the admin wrote since
/// stays. The new file replaces the old one in one step.
fn save(dir: &Path, write: &FolderWrite) {
    let folder = dir.join(write.plugin.replace([':', '/'], "."));
    let path = folder.join(&write.path);
    if let Err(e) = replace(&folder, &path, write) {
        tracing::warn!(
            file.path = %path.display(),
            minecraft.config.key = %write.key,
            exception.message = %e,
            "cannot add the key to the file"
        );
    }
}

fn replace(folder: &Path, path: &Path, write: &FolderWrite) -> Result<(), String> {
    let io = |e: std::io::Error| e.to_string();
    // The reader follows no link inside a folder, so the writer must not either.
    let linked = path
        .ancestors()
        .take_while(|p| *p != folder)
        .any(|p| std::fs::symlink_metadata(p).is_ok_and(|m| m.is_symlink()));
    if linked {
        return Err("a symbolic link is on the way".to_owned());
    }
    // The admin can have written the settings in the other format since.
    let settings = crate::config::SETTINGS_FILES;
    if settings.contains(&write.path.as_str()) {
        crate::config::settings_file(|name| name == write.path || folder.join(name).is_file())?;
    }
    let (old, permissions) = match std::fs::symlink_metadata(path) {
        Ok(meta) if !meta.is_file() => return Err("not a plain file".to_owned()),
        Ok(meta) => (
            std::fs::read_to_string(path).map_err(io)?,
            Some(meta.permissions()),
        ),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (String::new(), None),
        Err(e) => return Err(io(e)),
    };
    let Some(new) =
        crate::config::add_key(&write.path, &old, &write.key, &write.value, &write.comment)?
    else {
        return Ok(());
    };
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(io)?;
    }
    // A name that starts with `.` is not one of the plugin's files.
    let mut name = std::ffi::OsString::from(".");
    name.push(path.file_name().unwrap_or_default());
    let next = path.with_file_name(name);
    match std::fs::remove_file(&next) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(io(e)),
        _ => {}
    }
    let mut file = std::fs::File::create_new(&next).map_err(io)?;
    // Before the text: a file that only its owner reads stays one.
    if let Some(permissions) = permissions {
        file.set_permissions(permissions).map_err(io)?;
    }
    std::io::Write::write_all(&mut file, new.as_bytes()).map_err(io)?;
    std::fs::rename(&next, path).map_err(io)
}
