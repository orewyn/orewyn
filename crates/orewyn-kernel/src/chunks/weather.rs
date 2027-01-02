//! The weather as the loaded chunks of a world see it.

use std::sync::Arc;

use orewyn_shared::world::HeightmapKind;
use orewyn_shared::world::behaviour::{BlockBehaviour, Falls, Pos};
use orewyn_shared::world::spawning::SpawnView as _;
use orewyn_shared::world::weather::WeatherLevels;

use super::world::WorldChunks;

impl WorldChunks {
    /// Sets the rain and thunder that the behaviours of blocks and the light follow.
    pub(crate) fn set_weather(&mut self, weather: WeatherLevels) {
        self.weather = weather;
    }

    /// Whether it thunders here.
    pub(crate) fn thunders(&self) -> bool {
        self.weather.is_thundering()
    }

    /// The rain and thunder of the world now.
    pub(crate) fn weather_levels(&self) -> WeatherLevels {
        self.weather
    }

    /// Whether the dimension has a sky that lights it.
    pub(crate) fn has_sky_light(&self) -> bool {
        self.settings.dimension.sky_light
    }

    /// The height that rain and snow come down to in a column.
    pub(super) fn rain_surface(&self, x: i32, z: i32) -> Option<i32> {
        self.surface(x, z, HeightmapKind::MotionBlocking)
    }

    /// Whether rain falls on the block at a position.
    /// What the sky drops at `pos` now.
    pub(crate) fn falls_at(&self, pos: Pos) -> Falls {
        let mut said = self.providers.blocks.iter().map(|b| b.falls_at(self, pos));
        said.find(|&f| f != Falls::Nothing).unwrap_or_default()
    }

    pub(crate) fn rains_at(&self, pos: Pos) -> bool {
        self.providers.blocks.iter().any(|b| b.rains_at(self, pos))
    }

    /// The providers of the blocks, for the weather of columns and for lightning.
    pub(crate) fn block_providers(&self) -> impl Iterator<Item = &Arc<dyn BlockBehaviour>> {
        self.providers.blocks.iter()
    }
}
