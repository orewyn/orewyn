//! The weather ticks that a plugin holds: what each column is, and the call that gets them.

use orewyn_shared::world::behaviour::{Falls, Pos};
use orewyn_shared::world::packed;

use super::table::Claimed;
use crate::kernel::slot::port::Ask;
use crate::kernel::tick::State;

/// A column that a weather tick picked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WeatherColumn {
    /// The first free block above the ground, as a packed position.
    pub at: u64,
    /// What falls there now.
    pub falls: Falls,
}

impl Claimed {
    /// Whether a plugin holds the weather ticks, so that the core runs none.
    pub(crate) fn weather(&self) -> bool {
        self.weather.is_some()
    }

    /// The plugin that holds the weather ticks.
    pub(super) fn weather_owner(&self) -> Option<u16> {
        self.weather
    }

    /// Notes a column for the plugin that holds the weather ticks.
    pub(crate) fn note_column(&mut self, [x, y, z]: Pos, falls: Falls) {
        let at = packed::block([x, y, z].into());
        self.columns.push(WeatherColumn { at, falls });
    }
}

impl State {
    /// Gives the columns of one world to the plugin that holds the weather ticks.
    pub(super) fn call_weather(&mut self, world: &str, columns: &[WeatherColumn]) {
        let claimed = self.chunks.get(world).map(|c| &c.ticks.claimed);
        let Some(owner) = claimed.and_then(Claimed::weather_owner) else {
            return;
        };
        self.lend(world, owner, Ask::Weather(columns.to_vec()));
    }
}
