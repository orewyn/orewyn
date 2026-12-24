//! The weather of a world: the timers that are saved ([`Weather`]) and the rain
//! and thunder levels that follow them ([`WeatherLevels`]). What rain, snow and
//! lightning do to blocks is the block behaviour's.

mod cycle;
mod levels;

pub use cycle::Weather;
pub use levels::{WeatherChange, WeatherLevels, has_weather, tick};

#[cfg(test)]
mod tests;
