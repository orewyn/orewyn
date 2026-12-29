//! The spawn point: `Data.spawn` of `level.dat`, which vanilla has for the overworld, and
//! `data/orewyn/spawn.dat` of each other dimension, which only Orewyn reads.

use std::path::PathBuf;

use crate::wire::{Nbt, NbtCompound};

use crate::error::AnvilError;
use crate::world::{WorldFolder, read_gzip_nbt};

use super::{OVERWORLD, data, write_gzip_nbt};

/// The block of a spawn point, and its yaw and pitch.
type Spawn = ((i32, i32, i32), [f32; 2]);

pub(super) fn nbt((x, y, z): (i32, i32, i32), [yaw, pitch]: [f32; 2], of: &str) -> NbtCompound {
    NbtCompound::new()
        .with("pos", Nbt::IntArray(vec![x, y, z]))
        .with("pitch", Nbt::Float(pitch))
        .with("yaw", Nbt::Float(yaw))
        .with("dimension", Nbt::String(of.into()))
}

/// `None` without a valid `pos`. A missing angle is 0.
pub(super) fn parse(spawn: &NbtCompound) -> Option<Spawn> {
    let Some(Nbt::IntArray(pos)) = spawn.get("pos") else {
        return None;
    };
    let &[x, y, z] = pos.as_slice() else {
        return None;
    };
    let angle = |key: &str| match spawn.get(key) {
        Some(Nbt::Float(v)) if v.is_finite() => *v,
        _ => 0.0,
    };
    Some(((x, y, z), [angle("yaw"), angle("pitch")]))
}

impl WorldFolder {
    fn dimension_spawn(&self, dimension: &str) -> Result<PathBuf, AnvilError> {
        Ok(self.dimension_dir(dimension)?.join("data/orewyn/spawn.dat"))
    }

    /// The spawn point that was set in a dimension other than the overworld.
    ///
    /// # Errors
    ///
    /// Fails if the ID or the file is not valid.
    pub(crate) fn read_dimension_spawn(
        &self,
        dimension: &str,
    ) -> Result<Option<Spawn>, AnvilError> {
        let path = self.dimension_spawn(dimension)?;
        if !path.exists() {
            return Ok(None);
        }
        let root = read_gzip_nbt(&path)?;
        Ok(root.get("data").and_then(Nbt::as_compound).and_then(parse))
    }

    /// Writes the spawn point of a dimension. That of the overworld goes into an existing
    /// `level.dat`, whose other keys stay as they are.
    ///
    /// # Errors
    ///
    /// Fails if the ID is not valid or a file cannot be read or written.
    pub(crate) fn write_spawn(
        &self,
        dimension: &str,
        pos: (i32, i32, i32),
        rotation: [f32; 2],
        data_version: i32,
    ) -> Result<(), AnvilError> {
        let spawn = Nbt::Compound(nbt(pos, rotation, dimension));
        if dimension != OVERWORLD {
            let root = NbtCompound::new()
                .with("data", spawn)
                .with("DataVersion", Nbt::Int(data_version));
            return write_gzip_nbt(&self.dimension_spawn(dimension)?, &root);
        }
        if !self.level_dat().exists() {
            return Ok(());
        }
        let mut level = self.read_level_dat()?;
        let mut d = data(&level).cloned().unwrap_or_default();
        d.insert("spawn", spawn);
        level.insert("Data", Nbt::Compound(d));
        write_gzip_nbt(&self.level_dat(), &level)
    }
}
