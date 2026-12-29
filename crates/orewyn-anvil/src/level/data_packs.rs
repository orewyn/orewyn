//! `Data.DataPacks` of `level.dat`: the packs that are switched on and off.

use crate::error::AnvilError;
use crate::wire::{Nbt, NbtCompound};
use crate::world::WorldFolder;

use super::{data, strings, write_gzip_nbt};

impl WorldFolder {
    /// The data packs that `level.dat` switches on and off; none without the file.
    ///
    /// # Errors
    ///
    /// Fails if the file exists but is not valid.
    pub fn read_data_packs(&self) -> Result<orewyn_datapack::Lists, AnvilError> {
        if !self.level_dat().exists() {
            return Ok(orewyn_datapack::Lists::default());
        }
        let level = self.read_level_dat()?;
        let packs = data(&level)
            .and_then(|d| d.get("DataPacks"))
            .and_then(Nbt::as_compound);
        let names = |key: &str| match packs.and_then(|p| p.get(key)) {
            Some(Nbt::List(list)) => list
                .items()
                .iter()
                .filter_map(|n| match n {
                    Nbt::String(name) => Some(name.clone()),
                    _ => None,
                })
                .collect(),
            _ => Vec::new(),
        };
        Ok(orewyn_datapack::Lists {
            enabled: names("Enabled"),
            disabled: names("Disabled"),
        })
    }

    /// Writes which data packs are switched on and off into an existing `level.dat` and leaves
    /// every other key as it is. The names in `enabled` that are not of a folder, such as
    /// `vanilla`, stay.
    ///
    /// # Errors
    ///
    /// Fails if the file cannot be read or written.
    pub fn write_data_packs(&self, lists: &orewyn_datapack::Lists) -> Result<(), AnvilError> {
        if !self.level_dat().exists() {
            return Ok(());
        }
        let mut level = self.read_level_dat()?;
        let mut d = data(&level).cloned().unwrap_or_default();
        let kept = self.read_data_packs()?;
        let others = |names: Vec<String>| names.into_iter().filter(|n| !n.starts_with("file/"));
        let of = |others: Vec<String>, files: &[String]| {
            let names: Vec<&str> = others.iter().chain(files).map(String::as_str).collect();
            strings(&names)
        };
        let packs = NbtCompound::new()
            .with(
                "Enabled",
                of(others(kept.enabled).collect(), &lists.enabled),
            )
            .with(
                "Disabled",
                of(others(kept.disabled).collect(), &lists.disabled),
            );
        d.insert("DataPacks", Nbt::Compound(packs));
        level.insert("Data", Nbt::Compound(d));
        write_gzip_nbt(&self.level_dat(), &level)
    }
}
