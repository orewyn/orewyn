//! The weather of a world: the timers that are saved ([`Weather`]), the rain
//! and thunder levels that follow them ([`WeatherLevels`]), and where and how
//! often lightning strikes. What rain, snow and lightning do to blocks is the
//! block behaviour's.

mod cycle;
mod difficulty;
mod levels;
mod strike;

pub use cycle::Weather;
pub use difficulty::effective_difficulty;
pub use levels::{WeatherChange, WeatherLevels, has_weather, tick};
pub use strike::{is_lightning_tick, lightning_target, skeleton_trap};

#[cfg(test)]
mod tests;
