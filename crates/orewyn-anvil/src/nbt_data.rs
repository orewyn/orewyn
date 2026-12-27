//! `data/<namespace>/command_storage.dat`, which `host:nbt` reads and changes.

use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::level::write_gzip_nbt;
use crate::model::CommandStore;
use crate::wire::{Nbt, NbtCompound, encode_to_vec};
use crate::world::read_gzip_nbt;

/// The command storage in a world folder.
#[derive(Debug)]
pub struct AnvilCommandStorage {
    folder: Option<PathBuf>,
    data_version: i32,
    read_only: bool,
}

impl AnvilCommandStorage {
    /// The storage of the world in `folder`; without one it is kept in memory only.
    #[must_use]
    pub const fn new(folder: Option<PathBuf>, data_version: i32, read_only: bool) -> Self {
        Self {
            folder,
            data_version,
            read_only,
        }
    }

    /// The file of a namespace. The caller has checked that it is one folder name.
    fn file(&self, namespace: &str) -> Option<PathBuf> {
        let data = self.folder.as_ref()?.join("data").join(namespace);
        Some(data.join("command_storage.dat"))
    }
}

impl CommandStore for AnvilCommandStorage {
    fn load(&self, namespace: &str) -> Result<BTreeMap<String, Vec<u8>>, String> {
        let Some(path) = self.file(namespace).filter(|p| p.exists()) else {
            return Ok(BTreeMap::new());
        };
        let root = read_gzip_nbt(&path).map_err(|e| e.to_string())?;
        let data = root.get("data").and_then(Nbt::as_compound);
        let contents = data
            .and_then(|d| d.get("contents"))
            .and_then(Nbt::as_compound);
        let each = contents.into_iter().flat_map(NbtCompound::iter);
        Ok(each
            .filter_map(|(id, held)| Some((id.to_owned(), encode_to_vec(held.as_compound()?))))
            .collect())
    }

    fn save(&self, namespace: &str, storages: &BTreeMap<String, Vec<u8>>) -> Result<(), String> {
        let Some(path) = self.file(namespace).filter(|_| !self.read_only) else {
            return Ok(());
        };
        let mut contents = NbtCompound::new();
        for (id, bytes) in storages {
            contents.insert(id.as_str(), Nbt::Compound(crate::model::compound(bytes)?));
        }
        let data = NbtCompound::new().with("contents", Nbt::Compound(contents));
        let root = NbtCompound::new()
            .with("DataVersion", Nbt::Int(self.data_version))
            .with("data", Nbt::Compound(data));
        write_gzip_nbt(&path, &root).map_err(|e| e.to_string())
    }
}
