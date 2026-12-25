//! `data/orewyn/plugin_data.dat` of a dimension: what plugins store on its world. Vanilla
//! leaves the file alone.

use std::io;
use std::path::PathBuf;

use crate::model::values::SavedValues;
use crate::wire::{Nbt, NbtCompound, encode_to_vec};

use super::{invalid, read_data, write_data};
use crate::storage::anvil::error::AnvilError;
use crate::storage::anvil::world::WorldFolder;

/// The values of one dimension of a save, as a running instance keeps them.
#[derive(Debug, Clone)]
pub struct AnvilValues {
    /// The save.
    pub folder: PathBuf,
    /// The dimension, such as `minecraft:overworld`.
    pub dimension: String,
    /// The save is never written.
    pub read_only: bool,
}

impl AnvilValues {
    fn path(&self) -> Result<PathBuf, AnvilError> {
        let folder = WorldFolder::new(&self.folder);
        let dimension = folder.dimension_dir(&self.dimension)?;
        Ok(dimension.join("data/orewyn/plugin_data.dat"))
    }

    fn values(&self) -> Result<Vec<u8>, AnvilError> {
        let path = self.path()?;
        let Some(data) = read_data(&path)? else {
            return Ok(Vec::new());
        };
        let values = data.get("values").and_then(Nbt::as_compound);
        let values = values.ok_or_else(|| invalid(&path, "values"))?;
        Ok(encode_to_vec(values))
    }

    fn put(&self, mut values: &[u8]) -> Result<(), AnvilError> {
        let path = self.path()?;
        let values = if values.is_empty() {
            NbtCompound::new()
        } else {
            NbtCompound::decode_stored(&mut values).map_err(|_| invalid(&path, "values"))?
        };
        let version = i32::try_from(crate::vanilla::progress::DATA_VERSION).unwrap_or(i32::MAX);
        write_data(&path, version, vec![("values", Nbt::Compound(values))])
    }
}

impl SavedValues for AnvilValues {
    fn read(&self) -> io::Result<Vec<u8>> {
        self.values().map_err(io::Error::other)
    }

    fn write(&self, values: &[u8]) -> io::Result<()> {
        if self.read_only {
            return Ok(());
        }
        self.put(values).map_err(io::Error::other)
    }
}
