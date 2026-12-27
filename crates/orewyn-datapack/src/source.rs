//! The bytes of one pack: a folder, or a zip file with the folder's contents at its root.

use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use zip::ZipArchive;
use zip::result::ZipError;

/// The bytes of a file that a pack has, or why they cannot be read.
pub type Found = Result<Vec<u8>, io::Error>;

#[derive(Debug)]
pub(crate) enum Source {
    Folder(PathBuf),
    Zip(PathBuf),
}

/// A source that is open for reading.
pub(crate) enum Reader<'a> {
    Folder(&'a Path),
    Zip(Box<ZipArchive<File>>),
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

/// The file at `path`, if there is one, unless it is longer than `max`.
#[must_use]
pub fn read_file(path: &Path, max: u64) -> Option<Found> {
    path.is_file()
        .then(|| File::open(path).and_then(|f| bounded(f, max)))
}

/// The files under `root/prefix/data`, named from `root/prefix`. A link to a folder is not
/// followed, so no walk goes round.
fn walk(root: &Path, prefix: &str, most: usize) -> Vec<String> {
    let base = root.join(prefix);
    let mut found = Vec::new();
    let mut folders = vec!["data".to_owned()];
    while let Some(folder) = folders.pop() {
        let entries = std::fs::read_dir(base.join(&folder));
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

impl Source {
    /// The source at `path`, if it is a folder or a zip file.
    pub(crate) fn at(path: PathBuf) -> Option<Self> {
        if path.is_dir() {
            return Some(Self::Folder(path));
        }
        let zipped = path.extension().is_some_and(|e| e == "zip");
        zipped.then_some(Self::Zip(path))
    }

    pub(crate) fn path(&self) -> &Path {
        match self {
            Self::Folder(path) | Self::Zip(path) => path,
        }
    }

    /// Opens the source. A zip that cannot be opened is named in the log and hides no other
    /// pack's files.
    pub(crate) fn open(&self) -> Option<Reader<'_>> {
        match self {
            Self::Folder(root) => Some(Reader::Folder(root)),
            Self::Zip(path) => File::open(path)
                .map_err(ZipError::from)
                .and_then(ZipArchive::new)
                .map(|zip| Reader::Zip(Box::new(zip)))
                .inspect_err(|e| {
                    tracing::warn!(
                        file.path = %path.display(),
                        exception.message = %e,
                        "a data pack was not read"
                    );
                })
                .ok(),
        }
    }
}

impl Reader<'_> {
    /// The file `name`, with `/`. `None` if the source does not have it.
    pub(crate) fn read(&mut self, name: &str, max: u64) -> Option<Found> {
        match self {
            Self::Folder(root) => read_file(&root.join(name), max),
            Self::Zip(archive) => match archive.by_name(name) {
                Ok(entry) => Some(bounded(entry, max)),
                Err(ZipError::FileNotFound) => None,
                Err(e) => Some(Err(e.into())),
            },
        }
    }

    /// The files under `prefix/data/`, named from `prefix/`, at most `most` of them.
    pub(crate) fn names(&self, prefix: &str, most: usize) -> Vec<String> {
        match self {
            Self::Folder(root) => walk(root, prefix, most),
            Self::Zip(zip) => zip
                .file_names()
                .filter_map(Result::ok)
                .filter_map(|n| n.strip_prefix(prefix).map(str::to_owned))
                .filter(|n| n.starts_with("data/") && !n.ends_with('/'))
                .take(most)
                .collect(),
        }
    }
}
