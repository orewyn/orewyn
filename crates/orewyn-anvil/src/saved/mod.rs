//! The saved files of the world rules: `game_rules.dat`, `weather.dat`, `chunk_tickets.dat`,
//! `world_border.dat` and `scoreboard.dat`; what plugins store on a world, `data/orewyn/plugin_data.dat`; the default
//! game mode that was set, `data/orewyn/default_game_mode.dat`; and the maps, `maps/<id>.dat` and `maps/last_id.dat`.
//!
//! In 26.4.1 each is gzip NBT `{data: {...}, DataVersion}` under
//! `data/minecraft/`, not in `level.dat`. Game rules and weather are one for a
//! whole save, at its top; the world border is one for each dimension, in the
//! dimension's own `data/minecraft/`. Keys that orewyn does not know stay as they
//! are.

// ponytail: the DataVersion of an existing file is not checked, as for level.dat.
// Upgrade path: the saved-data fixes of the upgrade foundation (orewyn_storage::upgrade).

mod border;
mod game_mode;
mod maps;
mod rules;
mod scoreboard;
mod tickets;
mod time;
mod values;
mod weather;

pub use border::AnvilBorder;
pub use maps::AnvilMaps;
pub use rules::AnvilRules;
pub use scoreboard::AnvilScoreboard;
pub use tickets::AnvilTickets;
pub use time::{AnvilClock, END_CLOCK, OVERWORLD_CLOCK};
pub use values::AnvilValues;
pub use weather::AnvilWeather;

use std::path::{Path, PathBuf};

use crate::wire::{Nbt, NbtCompound};

use crate::error::AnvilError;
use crate::level::write_gzip_nbt;
use crate::world::{WorldFolder, read_gzip_nbt};

/// The folder of the saved data of a save or of a dimension.
const DATA: &str = "data/minecraft";

impl WorldFolder {
    fn saved_path(&self, file: &str) -> PathBuf {
        self.root().join(DATA).join(file)
    }
}

/// The `data` compound of a saved file, or `None` if there is no file.
fn read_data(path: &Path) -> Result<Option<NbtCompound>, AnvilError> {
    if !path.exists() {
        return Ok(None);
    }
    let root = read_gzip_nbt(path)?;
    match root.get("data").and_then(Nbt::as_compound) {
        Some(data) => Ok(Some(data.clone())),
        None => Err(invalid(path, "data")),
    }
}

/// Puts `values` into the `data` compound of a saved file, which may be new.
fn write_data(path: &Path, data_version: i32, values: Vec<(&str, Nbt)>) -> Result<(), AnvilError> {
    let mut data = read_data(path)?.unwrap_or_default();
    for (name, value) in values {
        data.insert(name, value);
    }
    let root = NbtCompound::new()
        .with("data", Nbt::Compound(data))
        .with("DataVersion", Nbt::Int(data_version));
    write_gzip_nbt(path, &root)
}

fn invalid(path: &Path, key: &str) -> AnvilError {
    AnvilError::corrupt(
        path.display().to_string(),
        format!("{key:?} is missing or has a wrong value"),
    )
}

/// The typed values of one `data` compound.
struct Fields<'a> {
    path: &'a Path,
    data: &'a NbtCompound,
}

impl Fields<'_> {
    fn get<T>(&self, key: &str, pick: impl FnOnce(&Nbt) -> Option<T>) -> Result<T, AnvilError> {
        self.data
            .get(key)
            .and_then(pick)
            .ok_or_else(|| invalid(self.path, key))
    }

    fn int(&self, key: &str) -> Result<i32, AnvilError> {
        self.get(key, |n| match n {
            Nbt::Int(v) => Some(*v),
            _ => None,
        })
    }

    fn long(&self, key: &str) -> Result<i64, AnvilError> {
        self.get(key, |n| match n {
            Nbt::Long(v) => Some(*v),
            _ => None,
        })
    }

    fn double(&self, key: &str) -> Result<f64, AnvilError> {
        self.get(key, |n| match n {
            Nbt::Double(v) => Some(*v),
            _ => None,
        })
    }

    fn bool(&self, key: &str) -> Result<bool, AnvilError> {
        self.get(key, |n| match n {
            Nbt::Byte(v) => Some(*v != 0),
            _ => None,
        })
    }
}

fn byte(value: bool) -> Nbt {
    Nbt::Byte(i8::from(value))
}

#[cfg(test)]
mod tests;
