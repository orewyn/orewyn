//! `Data.DataPacks` of `level.dat`: the packs that are switched on and off.

use crate::storage::anvil::error::AnvilError;
use crate::storage::anvil::world::WorldFolder;
use crate::wire::Nbt;

use super::data;

impl WorldFolder {
    /// The data packs that `level.dat` switches on and off; none without the file.
    ///
    /// # Errors
    ///
    /// Fails if the file exists but is not valid.
    pub(crate) fn read_data_packs(&self) -> Result<orewyn_datapack::Lists, AnvilError> {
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
}
