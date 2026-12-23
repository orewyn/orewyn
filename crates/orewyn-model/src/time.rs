//! The time of each world and the file that keeps it
//! ([ADR 0207](../../../docs/adr/0207-world-time.md)).

use std::collections::BTreeMap;
use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};

/// The file in a world's folder.
const FILE: &str = "orewyn-time.json";

/// The clocks of one world, in ticks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldTime {
    /// Ticks that the world has run.
    pub game: u64,
    /// The time of day: 0 is sunrise, one day is 24000.
    pub day: u64,
}

/// The time that `folder` keeps for a world; a new world starts at sunrise.
///
/// # Errors
///
/// The file exists and cannot be read.
pub fn read_time(folder: &Path, world: &str) -> io::Result<WorldTime> {
    Ok(read_all(folder)?.get(world).copied().unwrap_or_default())
}

/// Keeps the time of a world. Several dimensions can share a folder.
///
/// # Errors
///
/// The file cannot be read or written.
pub fn write_time(folder: &Path, world: &str, time: WorldTime) -> io::Result<()> {
    let mut all = read_all(folder)?;
    all.insert(world.to_owned(), time);
    let text = serde_json::to_string(&all)?;
    std::fs::create_dir_all(folder)?;
    let tmp = folder.join("orewyn-time.json.new");
    std::fs::write(&tmp, text)?;
    std::fs::rename(tmp, folder.join(FILE))
}

fn read_all(folder: &Path) -> io::Result<BTreeMap<String, WorldTime>> {
    match std::fs::read_to_string(folder.join(FILE)) {
        Ok(text) => Ok(serde_json::from_str(&text)?),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(BTreeMap::new()),
        Err(e) => Err(e),
    }
}
