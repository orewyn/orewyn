//! `world_border.dat` of a dimension.

use std::io;
use std::path::PathBuf;

use crate::model::rules::SavedBorder;
use crate::protocol::Nbt;
use crate::vanilla::rules::border::{Border, BorderSettings};

use super::{DATA, Fields, read_data, write_data};
use crate::storage::anvil::error::AnvilError;
use crate::storage::anvil::world::WorldFolder;

impl WorldFolder {
    fn border_path(&self, dimension: &str) -> Result<PathBuf, AnvilError> {
        Ok(self
            .dimension_dir(dimension)?
            .join(DATA)
            .join("world_border.dat"))
    }

    /// The world border of a dimension, or `None` if it has no file.
    ///
    /// # Errors
    ///
    /// Fails if the ID or the file is not valid.
    pub fn read_world_border(&self, dimension: &str) -> Result<Option<Border>, AnvilError> {
        let path = self.border_path(dimension)?;
        let Some(data) = read_data(&path)? else {
            return Ok(None);
        };
        let f = Fields {
            path: &path,
            data: &data,
        };
        let settings = BorderSettings {
            center_x: f.double("center_x")?,
            center_z: f.double("center_z")?,
            damage_per_block: f.double("damage_per_block")?,
            safe_zone: f.double("safe_zone")?,
            warning_blocks: f.int("warning_blocks")?,
            warning_time: f.int("warning_time")?,
            size: f.double("size")?,
            lerp_time: f.long("lerp_time")?,
            lerp_target: f.double("lerp_target")?,
        };
        Border::from_settings(&settings)
            .map(Some)
            .map_err(|e| AnvilError::corrupt(path.display().to_string(), e.to_string()))
    }

    /// Writes the world border of a dimension.
    ///
    /// # Errors
    ///
    /// Fails if the ID is not valid or the file cannot be read or written.
    pub fn write_world_border(
        &self,
        dimension: &str,
        border: &Border,
        data_version: i32,
    ) -> Result<(), AnvilError> {
        let s = border.settings();
        let values = vec![
            ("center_x", Nbt::Double(s.center_x)),
            ("center_z", Nbt::Double(s.center_z)),
            ("damage_per_block", Nbt::Double(s.damage_per_block)),
            ("safe_zone", Nbt::Double(s.safe_zone)),
            ("warning_blocks", Nbt::Int(s.warning_blocks)),
            ("warning_time", Nbt::Int(s.warning_time)),
            ("size", Nbt::Double(s.size)),
            ("lerp_time", Nbt::Long(s.lerp_time)),
            ("lerp_target", Nbt::Double(s.lerp_target)),
        ];
        write_data(&self.border_path(dimension)?, data_version, values)
    }
}

/// The world border of one dimension of a save, as a running instance keeps it.
#[derive(Debug, Clone)]
pub struct AnvilBorder {
    /// The save.
    pub folder: PathBuf,
    /// The dimension, such as `minecraft:overworld`.
    pub dimension: String,
    /// The save is never written.
    pub read_only: bool,
}

impl SavedBorder for AnvilBorder {
    fn read(&self) -> io::Result<Option<Border>> {
        let folder = WorldFolder::new(&self.folder);
        folder
            .read_world_border(&self.dimension)
            .map_err(io::Error::other)
    }

    fn write(&self, border: &Border) -> io::Result<()> {
        if self.read_only {
            return Ok(());
        }
        let version = i32::try_from(crate::vanilla::progress::DATA_VERSION).unwrap_or(i32::MAX);
        WorldFolder::new(&self.folder)
            .write_world_border(&self.dimension, border, version)
            .map_err(io::Error::other)
    }
}
