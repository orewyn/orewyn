//! `Data.difficulty_settings` of `level.dat`: the difficulty and the hardcore flag.

use crate::model::Difficulty;
use crate::wire::{Nbt, NbtCompound};

use crate::storage::anvil::error::AnvilError;
use crate::storage::anvil::world::WorldFolder;

use super::{data, write_gzip_nbt};

const SETTINGS: &str = "difficulty_settings";

fn child(of: Option<&NbtCompound>, key: &str) -> NbtCompound {
    let found = of.and_then(|c| c.get(key)).and_then(Nbt::as_compound);
    found.cloned().unwrap_or_default()
}

impl WorldFolder {
    /// The difficulty that `level.dat` holds; `None` without the file or the key.
    ///
    /// # Errors
    ///
    /// Fails if the file exists but is not valid.
    pub fn read_difficulty(&self) -> Result<Option<Difficulty>, AnvilError> {
        if !self.level_dat().exists() {
            return Ok(None);
        }
        let level = self.read_level_dat()?;
        let name = data(&level)
            .and_then(|d| d.get(SETTINGS))
            .and_then(Nbt::as_compound)
            .and_then(|s| s.get("difficulty"))
            .and_then(Nbt::as_str);
        Ok(name.and_then(Difficulty::parse))
    }

    /// Whether `level.dat` says that the world is hardcore. A level that was not upgraded
    /// yet keeps the flag as `Data.hardcore`.
    ///
    /// # Errors
    ///
    /// Fails if the file exists but is not valid.
    pub fn read_hardcore(&self) -> Result<bool, AnvilError> {
        if !self.level_dat().exists() {
            return Ok(false);
        }
        let level = self.read_level_dat()?;
        let d = data(&level);
        let settings = d.and_then(|d| d.get(SETTINGS)).and_then(Nbt::as_compound);
        let flag = |of: Option<&NbtCompound>| of.and_then(|c| c.get("hardcore")).cloned();
        Ok(matches!(flag(settings).or_else(|| flag(d)), Some(Nbt::Byte(v)) if v != 0))
    }

    /// Makes an existing `level.dat` hardcore, at difficulty `hard` as vanilla, and leaves
    /// every other key as it is.
    ///
    /// # Errors
    ///
    /// Fails if the file cannot be read or written.
    pub fn write_hardcore(&self) -> Result<(), AnvilError> {
        self.write_settings(|settings| {
            settings.insert("hardcore", Nbt::Byte(1));
            settings.insert("difficulty", Nbt::String(Difficulty::Hard.name().into()));
        })
    }

    /// Writes the difficulty into an existing `level.dat` and leaves every other key as it is.
    ///
    /// # Errors
    ///
    /// Fails if the file cannot be read or written.
    pub fn write_difficulty(&self, difficulty: Difficulty) -> Result<(), AnvilError> {
        self.write_settings(|settings| {
            settings.insert("difficulty", Nbt::String(difficulty.name().into()));
        })
    }

    /// Changes `difficulty_settings` of an existing `level.dat`.
    fn write_settings(&self, change: impl FnOnce(&mut NbtCompound)) -> Result<(), AnvilError> {
        if !self.level_dat().exists() {
            return Ok(());
        }
        let mut level = self.read_level_dat()?;
        let mut d = child(Some(&level), "Data");
        let mut settings = child(Some(&d), SETTINGS);
        change(&mut settings);
        d.insert(SETTINGS, Nbt::Compound(settings));
        level.insert("Data", Nbt::Compound(d));
        write_gzip_nbt(&self.level_dat(), &level)
    }
}
