//! The weather of a world. It has the saved timers ([`Weather`]) and the rain and thunder levels
//! that follow them ([`WeatherLevels`]). It also has where and how often lightning strikes. The
//! block behaviour owns what rain, snow and lightning do to blocks.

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
