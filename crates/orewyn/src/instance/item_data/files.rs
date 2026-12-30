//! Reads the `items` section of the prepared data file from the vanilla files.

use std::collections::BTreeMap;
use std::path::Path;

use crate::model::item::ItemFiles;

use super::{instruments, items, paintings, stations, trades};

/// Reads the files of `version`, the data of one game version. `ids` is the item registry.
pub(super) fn read(version: &Path, ids: &BTreeMap<String, i32>) -> anyhow::Result<ItemFiles> {
    let (items, banner_patterns) = items::read(version, ids)?;
    Ok(ItemFiles {
        items,
        instruments: instruments::read(version)?,
        paintings: paintings::read(version)?,
        stations: stations::read(version, banner_patterns)?,
        trades: trades::read(version)?,
    })
}
