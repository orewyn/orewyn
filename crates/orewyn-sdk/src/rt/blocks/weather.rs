//! `weather-ticks` of the behaviour export.

use alloc::string::String;

use super::{WitWorld, pos, with_level};
use crate::blocks::Falls;
use crate::world::exports::orewyn::block::behaviour::{Precipitation, WeatherColumn};

/// `weather-ticks` of the behaviour export.
///
/// # Errors
///
/// When the plugin has not been initialised.
pub fn weather_ticks(world: WitWorld, seed: u64, columns: &[WeatherColumn]) -> Result<(), String> {
    with_level(world, seed, |inst, ctx, level| {
        for column in columns {
            let falls = match column.falls {
                Precipitation::Nothing => Falls::Nothing,
                Precipitation::Rain => Falls::Rain,
                Precipitation::Snow => Falls::Snow,
            };
            inst.weather_tick(ctx, level, pos(column.at), falls);
        }
    })
}
