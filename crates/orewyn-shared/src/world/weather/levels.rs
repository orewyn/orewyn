//! The rain and thunder levels of one dimension, which fade towards the weather.

use super::Weather;
use crate::world::game_rules::{ADVANCE_WEATHER, GameRules};
use crate::world::ticks::TickRandom;

/// How far a level fades in one tick.
const FADE: f32 = 0.01;

/// Whether a dimension has weather: a sky, no ceiling, and not the End.
#[must_use]
pub fn has_weather(has_sky_light: bool, has_ceiling: bool, is_end: bool) -> bool {
    has_sky_light && !has_ceiling && !is_end
}

/// The rain and thunder levels, each from 0 to 1. They are not saved.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct WeatherLevels {
    rain: f32,
    thunder: f32,
}

impl WeatherLevels {
    /// The levels of a dimension as it loads: full for weather already going.
    #[must_use]
    pub fn loaded(weather: &Weather) -> Self {
        if !weather.raining {
            return Self::default();
        }
        Self {
            rain: 1.0,
            thunder: f32::from(u8::from(weather.thundering)),
        }
    }

    /// The rain level, which the client draws.
    #[must_use]
    pub fn rain(&self) -> f32 {
        self.rain
    }

    /// The raw thunder level, which the client is told.
    #[must_use]
    pub fn thunder(&self) -> f32 {
        self.thunder
    }

    /// Whether it rains as far as the rules care (a level above 0.2).
    #[must_use]
    pub fn is_raining(&self) -> bool {
        f64::from(self.rain) > 0.2
    }

    /// Whether it thunders as far as the rules care: thunder times rain above 0.9.
    #[must_use]
    pub fn is_thundering(&self) -> bool {
        f64::from(self.thunder * self.rain) > 0.9
    }

    /// Fades the levels one tick towards the weather. [`tick`] does this. Call it for each further
    /// dimension that shares the weather of one.
    #[must_use]
    pub fn fade(&mut self, weather: &Weather) -> WeatherChange {
        let was_raining = self.is_raining();
        let rain = toward(self.rain, weather.raining);
        let thunder = toward(self.thunder, weather.thundering);
        #[expect(clippy::float_cmp, reason = "vanilla sends a level when its bits move")]
        let change = WeatherChange {
            rain_level: (rain != self.rain).then_some(rain),
            thunder_level: (thunder != self.thunder).then_some(thunder),
            raining: None,
        };
        self.rain = rain;
        self.thunder = thunder;
        let raining = self.is_raining();
        WeatherChange {
            raining: (raining != was_raining).then_some(raining),
            ..change
        }
    }
}

fn toward(level: f32, on: bool) -> f32 {
    let next = if on { level + FADE } else { level - FADE };
    next.clamp(0.0, 1.0)
}

/// What one tick changed, for the players to be told.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct WeatherChange {
    /// The new rain level, if it moved.
    pub rain_level: Option<f32>,
    /// The new thunder level, if it moved.
    pub thunder_level: Option<f32>,
    /// Set when rain started (`true`) or stopped (`false`). Vanilla then also
    /// sends both levels again.
    pub raining: Option<bool>,
}

/// One weather tick of a dimension that has weather: the timers move if the
/// rule `advance_weather` holds, and the levels fade towards them.
pub fn tick(
    weather: &mut Weather,
    levels: &mut WeatherLevels,
    rules: &GameRules,
    random: &mut TickRandom,
) -> WeatherChange {
    if rules.bool(ADVANCE_WEATHER) {
        weather.advance(random);
    }
    levels.fade(weather)
}
