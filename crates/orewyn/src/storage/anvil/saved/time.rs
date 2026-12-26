//! The time of a save, as vanilla keeps it: each clock in `world_clocks.dat` and the age of
//! the world in `level.dat`
//! ([ADR-0221](../../../../../docs/adr/ADR-0221-world-time-in-vanillas-files.md)).

use crate::storage::file::{MAX_JSON, read_text_within};
use std::collections::BTreeMap;
use std::io;
use std::path::PathBuf;

use crate::model::time::{SavedClock, WorldTime};
use crate::wire::{Nbt, NbtCompound};
use serde::{Deserialize, Serialize};

use super::{byte, read_data, write_data};
use crate::storage::anvil::error::AnvilError;
use crate::storage::anvil::level::write_gzip_nbt;
use crate::storage::anvil::world::WorldFolder;
use crate::storage::write_atomic;

const FILE: &str = "world_clocks.dat";
/// The clock of the overworld, which also says how old the save is.
pub const OVERWORLD_CLOCK: &str = "minecraft:overworld";
/// The clock of the End.
pub const END_CLOCK: &str = "minecraft:the_end";
/// The file in which orewyn kept the time itself. What it holds wins over vanilla's files
/// until the first save moves it there.
const OLD_FILE: &str = "orewyn-time.json";

/// One entry of the old file.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
struct OldTime {
    game: u64,
    day: u64,
}

/// One clock of a save folder.
#[derive(Debug, Clone)]
pub struct AnvilClock {
    /// The save.
    pub folder: PathBuf,
    /// [`OVERWORLD_CLOCK`] or [`END_CLOCK`].
    pub clock: &'static str,
    /// The worlds that run on this clock, by ID, the one whose old entry counts first.
    pub worlds: Vec<String>,
    /// The save is never written.
    pub read_only: bool,
}

impl AnvilClock {
    fn old(&self) -> io::Result<BTreeMap<String, OldTime>> {
        match read_text_within(&self.folder.join(OLD_FILE), MAX_JSON) {
            Ok(text) => Ok(serde_json::from_str(&text)?),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(BTreeMap::new()),
            Err(e) => Err(e),
        }
    }

    /// Takes the worlds of this clock out of the old file.
    fn forget_old(&self) -> io::Result<()> {
        let mut all = self.old()?;
        let before = all.len();
        all.retain(|world, _| !self.worlds.contains(world));
        if all.len() == before {
            return Ok(());
        }
        let path = self.folder.join(OLD_FILE);
        if all.is_empty() {
            std::fs::remove_file(path)
        } else {
            write_atomic(&path, serde_json::to_string(&all)?.as_bytes())
        }
    }

    fn read_vanilla(&self) -> Result<Option<WorldTime>, AnvilError> {
        let folder = WorldFolder::new(&self.folder);
        let level = if folder.level_dat().exists() {
            let root = folder.read_level_dat()?;
            root.get("Data").and_then(Nbt::as_compound).cloned()
        } else {
            None
        };
        let long = |c: &NbtCompound, key: &str| match c.get(key) {
            Some(Nbt::Long(v)) => u64::try_from(*v).ok(),
            _ => None,
        };
        let age = level.as_ref().and_then(|d| long(d, "Time"));
        let clocks = read_data(&folder.saved_path(FILE))?;
        let clock = clocks
            .as_ref()
            .and_then(|c| c.get(self.clock))
            .and_then(Nbt::as_compound);
        // A save from before 26 that is not upgraded has the time of day here.
        let before = level
            .as_ref()
            .filter(|_| self.clock == OVERWORLD_CLOCK)
            .and_then(|d| long(d, "DayTime"));
        if age.is_none() && clock.is_none() && before.is_none() {
            return Ok(None);
        }
        let mut time = WorldTime {
            game: age.unwrap_or(0),
            day: before.unwrap_or(0),
            ..WorldTime::default()
        };
        if let Some(c) = clock {
            time.day = long(c, "total_ticks").unwrap_or(0);
            if let Some(Nbt::Float(v)) = c.get("partial_tick") {
                time.partial = *v;
            }
            if let Some(Nbt::Float(v)) = c.get("rate")
                && v.is_finite()
                && *v > 0.0
            {
                time.rate = *v;
            }
            time.paused = matches!(c.get("paused"), Some(Nbt::Byte(v)) if *v != 0);
        }
        Ok(Some(time))
    }

    fn write_vanilla(&self, time: WorldTime) -> Result<(), AnvilError> {
        let folder = WorldFolder::new(&self.folder);
        let long = |v: u64| Nbt::Long(i64::try_from(v).unwrap_or(i64::MAX));
        let clock = NbtCompound::new()
            .with("total_ticks", long(time.day))
            .with("partial_tick", Nbt::Float(time.partial))
            .with("rate", Nbt::Float(time.rate))
            .with("paused", byte(time.paused));
        let version = i32::try_from(crate::vanilla::progress::DATA_VERSION).unwrap_or(i32::MAX);
        write_data(
            &folder.saved_path(FILE),
            version,
            vec![(self.clock, Nbt::Compound(clock))],
        )?;
        // The age of a save is that of its overworld. Only an existing `level.dat` gets it.
        if self.clock == OVERWORLD_CLOCK && folder.level_dat().exists() {
            let mut root = folder.read_level_dat()?;
            if let Some(mut data) = root.get("Data").and_then(Nbt::as_compound).cloned() {
                data.insert("Time", long(time.game));
                root.insert("Data", Nbt::Compound(data));
                write_gzip_nbt(&folder.level_dat(), &root)?;
            }
        }
        Ok(())
    }
}

impl SavedClock for AnvilClock {
    fn read(&self) -> io::Result<Option<WorldTime>> {
        let all = self.old()?;
        if let Some(old) = self.worlds.iter().find_map(|w| all.get(w)) {
            return Ok(Some(WorldTime {
                game: old.game,
                day: old.day,
                ..WorldTime::default()
            }));
        }
        self.read_vanilla().map_err(io::Error::other)
    }

    fn write(&self, time: WorldTime) -> io::Result<()> {
        if self.read_only {
            return Ok(());
        }
        self.write_vanilla(time).map_err(io::Error::other)?;
        self.forget_old()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clock(dir: &std::path::Path) -> AnvilClock {
        AnvilClock {
            folder: dir.to_owned(),
            clock: OVERWORLD_CLOCK,
            worlds: vec!["test:world".to_owned()],
            read_only: false,
        }
    }

    #[test]
    fn a_written_time_is_in_vanillas_files_and_reads_back() {
        let dir = tempfile::tempdir().unwrap();
        let world = WorldFolder::new(dir.path());
        world
            .write_level_info(
                "w",
                1,
                (0, 64, 0),
                5141,
                &orewyn_shared::world::Preset::Normal,
            )
            .unwrap();
        let time = WorldTime {
            game: 30,
            day: 24_005,
            paused: true,
            ..WorldTime::default()
        };
        clock(dir.path()).write(time).unwrap();
        assert_eq!(clock(dir.path()).read().unwrap(), Some(time));
        let data = read_data(&world.saved_path(FILE)).unwrap().unwrap();
        let saved = data.get(OVERWORLD_CLOCK).and_then(Nbt::as_compound);
        assert_eq!(
            saved.and_then(|c| c.get("total_ticks")),
            Some(&Nbt::Long(24_005))
        );
    }

    #[test]
    fn an_old_file_is_carried_over_and_removed() {
        let dir = tempfile::tempdir().unwrap();
        let old = dir.path().join("orewyn-time.json");
        std::fs::write(&old, r#"{"test:world":{"game":7,"day":13000}}"#).unwrap();
        let clock = clock(dir.path());
        let time = clock.read().unwrap().unwrap();
        assert_eq!((time.game, time.day), (7, 13_000));
        clock.write(time).unwrap();
        assert!(!old.exists());
        assert_eq!(clock.read().unwrap().map(|t| t.day), Some(13_000));
    }

    #[test]
    fn an_old_clock_file_over_the_limit_is_not_read() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::File::create(dir.path().join(OLD_FILE))
            .unwrap()
            .set_len(MAX_JSON + 1)
            .unwrap();
        let error = clock(dir.path()).old().err().unwrap();
        assert!(error.to_string().contains("size limit"), "{error}");
    }
}
