//! `weather.dat`.

use crate::protocol::Nbt;
use crate::vanilla::rules::weather::Weather;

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
