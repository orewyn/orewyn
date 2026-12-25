//! One data pack: a folder, or a zip file with the folder's contents at its root.

use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use zip::ZipArchive;
use zip::result::ZipError;

/// The bytes of a file that a pack has, or why they cannot be read.
pub(super) type Found = Result<Vec<u8>, io::Error>;

pub(super) enum Pack {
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

impl Pack {
    /// The pack at `path`, if it is one.
    pub(super) fn at(path: PathBuf) -> Option<Self> {
        if path.is_dir() {
            return Some(Self::Folder(path));
        }
        let zipped = path.extension().is_some_and(|e| e == "zip");
        zipped.then_some(Self::Zip(path))
    }

    /// The file `entry` of the pack. `None` if the pack does not have it.
    pub(super) fn read(&self, entry: &Path, max: u64) -> Option<Found> {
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
                    .inspect_err(|e| tracing::warn!("data pack {}: {e}", path.display()))
                    .ok()?;
                // A zip names its entries with `/` on every system.
                let parts: Vec<_> = entry.iter().map(|p| p.to_string_lossy()).collect();
                unzipped(&mut archive, &parts.join("/"), max)
            }
        }
    }
}
