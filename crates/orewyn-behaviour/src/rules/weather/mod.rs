//! The weather of a world: the timers that are saved ([`Weather`]), the rain
//! and thunder levels that follow them ([`WeatherLevels`]), and what rain,
//! and snow do to a chunk.

mod precipitation;

pub use orewyn_shared::world::weather::{Weather, WeatherChange, WeatherLevels, has_weather, tick};
pub use precipitation::{Precipitation, SnowSpot, Spot, freezes, precipitation, snow_layers};

#[cfg(test)]
mod tests;
