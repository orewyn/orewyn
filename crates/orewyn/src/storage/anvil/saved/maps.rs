//! `maps/<id>.dat` and `maps/last_id.dat` of a save, as far as a cartography table needs.
//!
//! `ponytail:` each look at a map reads its file on the tick thread, and nothing draws maps.
//! Upgrade path: the maps milestone, which keeps the loaded maps in memory and writes them
//! with the saves.

use std::path::{Path, PathBuf};

use crate::model::item::{ItemStack, MapChange, Maps, NewMap};
use crate::storage::anvil::crafting::{components, number, with};
use crate::storage::anvil::error::AnvilError;
use crate::storage::anvil::world::WorldFolder;
use crate::wire::{Nbt, NbtCompound};

use super::{byte, invalid, read_data, write_data};

const LAST: &str = "maps/last_id.dat";
const ID: &str = "minecraft:map_id";
const MARK: &str = "minecraft:map_post_processing";
/// The furthest scale of a map.
const MAX_SCALE: i8 = 4;
/// The bytes of the 128 by 128 pixels.
const PIXELS: usize = 128 * 128;

/// The maps of one save.
#[derive(Debug, Clone)]
pub struct AnvilMaps {
    folder: PathBuf,
    data_version: i32,
    read_only: bool,
}

impl AnvilMaps {
    /// The maps of the save in `folder`.
    #[must_use]
    pub fn new(folder: impl AsRef<Path>, data_version: i32) -> Self {
        Self {
            folder: folder.as_ref().to_owned(),
            data_version,
            read_only: false,
        }
    }

    /// A save that keeps no new map, so nothing is scaled or locked. It still tells which
    /// maps it has.
    #[must_use]
    pub fn read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }

    fn path(&self, file: &str) -> PathBuf {
        WorldFolder::new(&self.folder).saved_path(file)
    }

    fn read(&self, id: i32) -> Result<Option<NbtCompound>, AnvilError> {
        read_data(&self.path(&format!("maps/{id}.dat")))
    }

    /// The highest ID in use; -1 for a save without maps.
    fn last(&self) -> Result<i32, AnvilError> {
        let path = self.path(LAST);
        match read_data(&path)?.as_ref().and_then(|d| d.get("map")) {
            Some(Nbt::Int(last)) => Ok(*last),
            Some(_) => Err(invalid(&path, "map")),
            None => Ok(-1),
        }
    }

    fn create(&self, new: NewMap) -> Result<(), AnvilError> {
        let path = self.path(&format!("maps/{}.dat", new.from));
        let old = self.read(new.from)?.ok_or_else(|| invalid(&path, "data"))?;
        let data = match new.change {
            MapChange::Lock => locked(&old),
            MapChange::Scale => scaled(&old).ok_or_else(|| invalid(&path, "xCenter"))?,
        };
        let values = data.iter().map(|(k, v)| (k, v.clone())).collect();
        write_data(
            &self.path(&format!("maps/{}.dat", new.id)),
            self.data_version,
            values,
        )
    }

    fn write(&self, maps: &[NewMap]) -> Result<(), AnvilError> {
        let mut last = self.last()?;
        for &new in maps {
            // The ID is used up first, so a failure never hands it out twice.
            last = last.max(new.id);
            let values = vec![("map", Nbt::Int(last))];
            write_data(&self.path(LAST), self.data_version, values)?;
            self.create(new)?;
        }
        Ok(())
    }
}

fn flag(data: &NbtCompound, key: &str) -> bool {
    number(data.get(key)).is_some_and(|v| v != 0)
}

fn scale(data: &NbtCompound) -> i8 {
    let scale = number(data.get("scale")).unwrap_or(0);
    i8::try_from(scale.clamp(0, MAX_SCALE.into())).unwrap_or(0)
}

/// Vanilla's `locked`: everything but the item frames, and no more changes.
fn locked(old: &NbtCompound) -> NbtCompound {
    let mut data = NbtCompound::new();
    for (key, value) in old
        .iter()
        .filter(|(k, _)| !["frames", "locked"].contains(k))
    {
        data.insert(key, value.clone());
    }
    data.insert("locked", byte(true));
    data
}

/// Vanilla's `scaled`: an empty map one step further out, on the grid of that scale.
fn scaled(old: &NbtCompound) -> Option<NbtCompound> {
    let scale = (scale(old) + 1).min(MAX_SCALE);
    let size = 128_i32 << scale;
    let center = |key: &str| {
        let at = number(old.get(key))?.checked_add(64)?;
        let cell = at.div_euclid(size).checked_mul(size)?;
        cell.checked_add(size / 2 - 64).map(Nbt::Int)
    };
    let mut data = NbtCompound::new()
        .with("dimension", old.get("dimension")?.clone())
        .with("xCenter", center("xCenter")?)
        .with("zCenter", center("zCenter")?)
        .with("scale", Nbt::Byte(scale))
        .with("colors", Nbt::ByteArray(vec![0; PIXELS]));
    for key in ["trackingPosition", "unlimitedTracking"] {
        if let Some(value) = old.get(key) {
            data.insert(key, value.clone());
        }
    }
    Some(data)
}

impl Maps for AnvilMaps {
    fn saved(&self, map: &ItemStack) -> bool {
        let id = number(components(map).get(ID));
        id.is_some_and(|id| {
            let data = self.read(id);
            data.map_err(|e| tracing::error!(exception.message = %e, "a map was not read"))
                .is_ok_and(|d| d.is_some())
        })
    }

    fn offer(&self, map: &ItemStack, change: MapChange) -> Option<ItemStack> {
        if self.read_only {
            return None;
        }
        let mut kept = components(map);
        let id = number(kept.get(ID))?;
        let data = self
            .read(id)
            .map_err(|e| tracing::error!(exception.message = %e, "a map was not read"))
            .ok()??;
        let extendable = map.kind.name == "minecraft:filled_map" && scale(&data) < MAX_SCALE;
        if flag(&data, "locked") || (change == MapChange::Scale && !extendable) {
            return None;
        }
        let mark = i32::from(change == MapChange::Scale);
        kept.insert(MARK, Nbt::Int(mark));
        with(&map.kind, 1, map.damage, &kept)
    }

    fn take(&self, offered: &ItemStack, ahead: usize) -> Option<(ItemStack, NewMap)> {
        let old = components(offered);
        let from = number(old.get(ID))?;
        let change = match number(old.get(MARK))? {
            0 => MapChange::Lock,
            _ => MapChange::Scale,
        };
        let last = self
            .last()
            .map_err(|e| tracing::error!(exception.message = %e, "the last map ID was not read"))
            .ok()?;
        let id = last
            .checked_add(i32::try_from(ahead).ok()?)?
            .checked_add(1)?;
        let mut kept = NbtCompound::new();
        for (key, value) in old.iter().filter(|(k, _)| *k != MARK) {
            kept.insert(key, value.clone());
        }
        kept.insert(ID, Nbt::Int(id));
        let stack = with(&offered.kind, offered.count, offered.damage, &kept)?;
        Some((stack, NewMap { id, from, change }))
    }

    fn save(&self, maps: &[NewMap]) -> Result<(), String> {
        self.write(maps).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests;
