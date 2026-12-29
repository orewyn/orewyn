//! A world of the subject in a folder of its own, and what that folder holds.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use orewyn_model::model::world_storage::{WorldMeta, WorldStorage};
use orewyn_shared::world::Chunk;

use crate::{Subject, WORLD, overworld};

/// A world of the subject in a folder of its own.
pub(crate) struct Folder {
    dir: tempfile::TempDir,
    pub(crate) path: String,
}

impl Folder {
    pub(crate) fn new(subject: &Subject<'_>) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(subject.path).to_str().unwrap().to_owned();
        Self { dir, path }
    }

    pub(crate) fn open(&self, subject: &Subject<'_>) -> (Box<dyn WorldStorage>, WorldMeta) {
        let storage = (subject.provider)();
        let meta = storage.open(WORLD, &self.path, &overworld());
        (storage, meta.unwrap())
    }

    /// Saves `chunks` and closes the world.
    pub(crate) fn keep(&self, subject: &Subject<'_>, chunks: &[Chunk]) {
        let (storage, _) = self.open(subject);
        storage.save(WORLD, chunks).unwrap();
        storage.close(WORLD).unwrap();
    }

    /// The size and time of every file of the folder. A file that goes away while they are
    /// read is left out.
    pub(crate) fn stamps(&self) -> BTreeMap<PathBuf, (u64, Option<SystemTime>)> {
        let mut out = BTreeMap::new();
        stamps_into(self.dir.path(), &mut out);
        out
    }

    /// Every file of the folder with its content.
    pub(crate) fn files(&self) -> BTreeMap<PathBuf, Vec<u8>> {
        let mut out = BTreeMap::new();
        read_into(self.dir.path(), &mut out);
        out
    }
}

fn read_into(dir: &Path, out: &mut BTreeMap<PathBuf, Vec<u8>>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            out.insert(path.clone(), Vec::new());
            read_into(&path, out);
        } else {
            out.insert(path.clone(), std::fs::read(&path).unwrap());
        }
    }
}

fn stamps_into(dir: &Path, out: &mut BTreeMap<PathBuf, (u64, Option<SystemTime>)>) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if meta.is_dir() {
            stamps_into(&entry.path(), out);
        } else {
            out.insert(entry.path(), (meta.len(), meta.modified().ok()));
        }
    }
}
