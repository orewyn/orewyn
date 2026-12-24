//! `weather.dat`.

use std::io;
use std::path::PathBuf;

use crate::model::rules::SavedWeather;
use crate::wire::Nbt;
use orewyn_shared::world::weather::Weather;

use super::{Fields, byte, read_data, write_data};
use crate::storage::anvil::error::AnvilError;
use crate::storage::anvil::world::WorldFolder;

const FILE: &str = "weather.dat";

impl WorldFolder {
    /// The weather of the save, or `None` if it has no file.
    ///
    /// # Errors
    ///
    /// Fails if the file is not valid.
    pub fn read_weather(&self) -> Result<Option<Weather>, AnvilError> {
        let path = self.saved_path(FILE);
        let Some(data) = read_data(&path)? else {
            return Ok(None);
        };
        let f = Fields {
            path: &path,
            data: &data,
        };
        Ok(Some(Weather {
            clear_weather_time: f.int("clear_weather_time")?,
            rain_time: f.int("rain_time")?,
            thunder_time: f.int("thunder_time")?,
            raining: f.bool("raining")?,
            thundering: f.bool("thundering")?,
        }))
    }

    /// Writes the weather of the save.
    ///
    /// # Errors
    ///
    /// Fails if the file cannot be read or written.
    pub fn write_weather(&self, w: &Weather, data_version: i32) -> Result<(), AnvilError> {
        let values = vec![
            ("clear_weather_time", Nbt::Int(w.clear_weather_time)),
            ("rain_time", Nbt::Int(w.rain_time)),
            ("thunder_time", Nbt::Int(w.thunder_time)),
            ("raining", byte(w.raining)),
            ("thundering", byte(w.thundering)),
        ];
        write_data(&self.saved_path(FILE), data_version, values)
    }
}

/// The weather of a save, as a running instance keeps it.
#[derive(Debug, Clone)]
pub struct AnvilWeather {
    /// The save.
    pub folder: PathBuf,
    /// The save is never written.
    pub read_only: bool,
}

impl SavedWeather for AnvilWeather {
    fn read(&self) -> io::Result<Option<Weather>> {
        let folder = WorldFolder::new(&self.folder);
        folder.read_weather().map_err(io::Error::other)
    }

    fn write(&self, weather: &Weather) -> io::Result<()> {
        if self.read_only {
            return Ok(());
        }
        let version = i32::try_from(crate::vanilla::progress::DATA_VERSION).unwrap_or(i32::MAX);
        WorldFolder::new(&self.folder)
            .write_weather(weather, version)
            .map_err(io::Error::other)
    }
}
