//! One data pack: a folder, or a zip file with the folder's contents at its root.

use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use zip::ZipArchive;
use zip::result::ZipError;

/// The bytes of a file that a pack has, or why they cannot be read.
pub(crate) type Found = Result<Vec<u8>, io::Error>;

pub(crate) enum Pack {
    Folder(PathBuf),
    Zip(PathBuf),
}

/// All of `from`, unless it is longer than `max`.
fn bounded(from: impl Read, max: u64) -> Found {
    let mut bytes = Vec::new();
    from.take(max.saturating_add(1)).read_to_end(&mut bytes)?;
    if u64::try_from(bytes.len()).is_ok_and(|n| n <= max) {
        Ok(bytes)
    } else {
        Err(io::Error::other(format!("longer than {max} bytes")))
    }
}

/// The entry `name` of the zip file. `None` if it has none.
fn unzipped(archive: &mut ZipArchive<File>, name: &str, max: u64) -> Option<Found> {
    match archive.by_name(name) {
        Ok(entry) => Some(bounded(entry, max)),
        Err(ZipError::FileNotFound) => None,
        Err(e) => Some(Err(e.into())),
    }
}

/// The files under `root/data`. A link to a folder is not followed, so no walk goes round.
fn walk(root: &Path, most: usize) -> Vec<String> {
    let mut found = Vec::new();
    let mut folders = vec!["data".to_owned()];
    while let Some(folder) = folders.pop() {
        let entries = std::fs::read_dir(root.join(&folder));
        for entry in entries.into_iter().flatten().flatten() {
            if found.len() + folders.len() >= most {
                return found;
            }
            let name = format!("{folder}/{}", entry.file_name().to_string_lossy());
            match entry.file_type() {
                Ok(t) if t.is_dir() => folders.push(name),
                Ok(_) => found.push(name),
                Err(_) => {}
            }
        }
    }
    found
}

impl Pack {
    /// The pack at `path`, if it is one.
    pub(crate) fn at(path: PathBuf) -> Option<Self> {
        if path.is_dir() {
            return Some(Self::Folder(path));
        }
        let zipped = path.extension().is_some_and(|e| e == "zip");
        zipped.then_some(Self::Zip(path))
    }

    /// The packs of a world, in the order of their names.
    pub(crate) fn of_world(world: &Path) -> Vec<Self> {
        let entries = std::fs::read_dir(world.join("datapacks"));
        let mut paths: Vec<PathBuf> = entries
            .into_iter()
            .flatten()
            .filter_map(|e| Some(e.ok()?.path()))
            .collect();
        paths.sort();
        paths.into_iter().filter_map(Self::at).collect()
    }

    /// The paths of the files under `data/` of the pack, with `/`, at most `most` of them.
    pub(crate) fn files(&self, most: usize) -> Vec<String> {
        match self {
            Self::Folder(root) => walk(root, most),
            Self::Zip(path) => File::open(path)
                .map_err(ZipError::from)
                .and_then(ZipArchive::new)
                .map(|zip| {
                    let names = zip
                        .file_names()
                        .filter_map(Result::ok)
                        .filter(|n| n.starts_with("data/"));
                    names.take(most).map(std::borrow::Cow::into_owned).collect()
                })
                .inspect_err(|e| {
                    tracing::warn!(
                    file.path = %path.display(),
                    exception.message = %e,
                    "a data pack was not read");
                })
                .unwrap_or_default(),
        }
    }

    /// Reads each of `files` in turn, opening a zip file once. `take` gets what was read
    /// and says how long the next file may be.
    pub(crate) fn read_each(
        &self,
        files: &[String],
        mut max: u64,
        mut take: impl FnMut(&str, Found) -> u64,
    ) {
        let mut archive = match self {
            Self::Folder(_) => None,
            Self::Zip(path) => {
                let opened = File::open(path)
                    .map_err(ZipError::from)
                    .and_then(ZipArchive::new)
                    .inspect_err(|e| {
                        tracing::warn!(
                        file.path = %path.display(),
                        exception.message = %e,
                        "a data pack was not read");
                    })
                    .ok();
                let Some(opened) = opened else { return };
                Some(opened)
            }
        };
        for file in files {
            let found = match &mut archive {
                Some(archive) => unzipped(archive, file, max),
                None => self.read(Path::new(file), max),
            };
            if let Some(found) = found {
                max = take(file, found);
            }
        }
    }

    /// The file `entry` of the pack. `None` if the pack does not have it.
    pub(crate) fn read(&self, entry: &Path, max: u64) -> Option<Found> {
        match self {
            Self::Folder(root) => {
                let path = root.join(entry);
                path.is_file()
                    .then(|| File::open(&path).and_then(|f| bounded(f, max)))
            }
            Self::Zip(path) => {
                // A zip that cannot be opened hides no other pack's files.
                let mut archive = File::open(path)
                    .map_err(ZipError::from)
                    .and_then(ZipArchive::new)
                    .inspect_err(|e| {
                        tracing::warn!(
                        file.path = %path.display(),
                        exception.message = %e,
                        "a data pack was not read");
                    })
                    .ok()?;
                // A zip names its entries with `/` on every system.
                let parts: Vec<_> = entry.iter().map(|p| p.to_string_lossy()).collect();
                unzipped(&mut archive, &parts.join("/"), max)
            }
        }
    }
}
