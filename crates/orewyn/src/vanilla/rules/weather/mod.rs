//! The weather of a world: the timers that are saved ([`Weather`]), the rain
//! and thunder levels that follow them ([`WeatherLevels`]), and what rain,
//! snow and lightning do to a chunk.

mod difficulty;
mod lightning;
mod precipitation;
mod random;

pub use difficulty::effective_difficulty;
pub use lightning::{is_lightning_tick, lightning_target, skeleton_trap};
pub use orewyn_shared::world::weather::{Weather, WeatherChange, WeatherLevels, has_weather, tick};
pub use precipitation::{
    Precipitation, SnowSpot, Spot, freezes, is_precipitation_tick, is_raining_at, precipitation,
    snow_layers,
};
pub use random::BlockRandom;

#[cfg(test)]
mod tests;
