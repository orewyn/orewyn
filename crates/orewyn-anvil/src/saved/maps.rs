//! `maps/<id>.dat` and `maps/last_id.dat` of a save, and the map components of items.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::crafting::{components, number, with};
use crate::error::AnvilError;
use crate::model::item::{ItemKind, ItemStack, MapChange, MapStore, MapTarget};
use crate::model::map::MapData;
use crate::wire::{Nbt, NbtCompound};
use crate::world::WorldFolder;

use super::{invalid, read_data, write_data};

mod file;
mod targets;

const LAST: &str = "maps/last_id.dat";
const ID: &str = "minecraft:map_id";
const MARK: &str = "minecraft:map_post_processing";

/// The maps of one save.
#[derive(Debug, Clone)]
pub struct AnvilMaps {
    /// `None` where no world is saved: maps then live in memory alone.
    folder: Option<WorldFolder>,
    data_version: i32,
    read_only: bool,
}

impl AnvilMaps {
    /// The maps of the save in `folder`.
    #[must_use]
    pub fn new(folder: impl AsRef<Path>, data_version: i32) -> Self {
        Self::of(WorldFolder::new(folder.as_ref()), data_version)
    }

    /// The maps of the save in `folder`, which name its worlds by dimension
    /// ([`WorldFolder::with_worlds`]).
    #[must_use]
    pub const fn of(folder: WorldFolder, data_version: i32) -> Self {
        Self {
            folder: Some(folder),
            data_version,
            read_only: false,
        }
    }

    /// The maps of an instance that saves no world, which are gone when it stops.
    #[must_use]
    pub fn unsaved(data_version: i32) -> Self {
        Self {
            folder: None,
            data_version,
            read_only: false,
        }
    }

    /// A save that keeps no new map and no drawing. It still tells which maps it has.
    #[must_use]
    pub fn read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }

    fn path(&self, file: &str) -> Option<PathBuf> {
        let folder = self.folder.as_ref()?;
        Some(folder.saved_path(file))
    }

    fn load(&self, id: i32) -> Result<Option<MapData>, AnvilError> {
        let Some(path) = self.path(&format!("maps/{id}.dat")) else {
            return Ok(None);
        };
        let data = read_data(&path)?;
        let mut map = data.map(|d| file::decode(&path, &d)).transpose()?;
        if let (Some(map), Some(folder)) = (&mut map, &self.folder) {
            map.dimension = folder.worlds.world(&map.dimension);
        }
        Ok(map)
    }

    /// The highest ID in use; -1 for a save without maps.
    fn last(&self) -> Result<i32, AnvilError> {
        let Some(path) = self.path(LAST) else {
            return Ok(-1);
        };
        match read_data(&path)?.as_ref().and_then(|d| d.get("map")) {
            Some(Nbt::Int(last)) => Ok(*last),
            Some(_) => Err(invalid(&path, "map")),
            None => Ok(-1),
        }
    }

    fn store(&self, id: i32, map: &MapData) -> Result<(), AnvilError> {
        let data = self.path(&format!("maps/{id}.dat"));
        let paths = self.path(LAST).zip(data);
        let Some(((last, data), folder)) = paths.zip(self.folder.as_ref()) else {
            return Ok(());
        };
        // The ID is used up first, so a failure never hands it out twice.
        if id > self.last()? {
            let values = vec![("map", Nbt::Int(id))];
            write_data(&last, self.data_version, values)?;
        }
        let old = read_data(&data)?;
        let dimension = folder.worlds.dimension(&map.dimension);
        let values = file::encode(map, &dimension, old.as_ref());
        write_data(&data, self.data_version, values)
    }
}

impl MapStore for AnvilMaps {
    fn read(&self, id: i32) -> Result<Option<MapData>, String> {
        self.load(id).map_err(|e| e.to_string())
    }

    fn write(&self, id: i32, map: &MapData) -> Result<(), String> {
        if self.read_only {
            return Ok(());
        }
        self.store(id, map).map_err(|e| e.to_string())
    }

    fn last_id(&self) -> Result<i32, String> {
        self.last().map_err(|e| e.to_string())
    }

    fn writable(&self) -> bool {
        !self.read_only
    }

    fn map_id(&self, stack: &ItemStack) -> Option<i32> {
        // Every tick asks this of every stack a player carries: decode only those that
        // name the component.
        let names = stack.components.windows(ID.len());
        if !names.into_iter().any(|w| w == ID.as_bytes()) {
            return None;
        }
        number(components(stack).get(ID))
    }

    fn mark(&self, stack: &ItemStack) -> Option<MapChange> {
        match number(components(stack).get(MARK))? {
            0 => Some(MapChange::Lock),
            _ => Some(MapChange::Scale),
        }
    }

    fn stamped(
        &self,
        kind: &Arc<ItemKind>,
        count: u8,
        base: &ItemStack,
        id: i32,
        mark: Option<MapChange>,
    ) -> Option<ItemStack> {
        let mut kept = NbtCompound::new();
        for (key, value) in components(base).iter().filter(|(k, _)| *k != MARK) {
            kept.insert(key, value.clone());
        }
        kept.insert(ID, Nbt::Int(id));
        if let Some(mark) = mark {
            kept.insert(MARK, Nbt::Int(i32::from(mark == MapChange::Scale)));
        }
        with(kind, count, base.damage, &kept)
    }

    fn targets(&self, stack: &ItemStack) -> Vec<MapTarget> {
        targets::of(&components(stack))
    }
}

#[cfg(test)]
mod tests;
