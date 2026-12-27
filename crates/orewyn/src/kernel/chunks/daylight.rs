//! The dimming of the sky light over the day and by the weather.

use orewyn_shared::world::DimensionType;
use orewyn_shared::world::behaviour::BlockView as _;
use orewyn_shared::world::weather::WeatherLevels;

use super::world::WorldChunks;

/// The `sun_angle` track of the `day` timeline: a turn from noon to noon, eased by this
/// cubic Bézier curve.
const SUN_EASE: [f32; 4] = [0.362, 0.241, 0.638, 0.759];
const NOON: u64 = 6_000;

/// The sky light level that rain and thunder pull towards, and how hard: vanilla's weather
/// layers of the environment attribute `sky_light_level`.
const WEATHER_LEVEL: f32 = 4.0;
const RAIN_ALPHA: f32 = 0.312_5;
const THUNDER_ALPHA: f32 = 0.527_343_75;

/// How much the sky light is dimmed at a time of day: the `sky_light_level` track of vanilla's
/// `day` timeline, which multiplies 15 by 1 in the day and by 4 / 15 at night.
/// `again` is for a second layer of the timeline, over the weather.
pub(super) fn darkening(day_time: u64, weather: WeatherLevels, again: bool) -> u8 {
    const DUSK: (u64, u64) = (11_867, 13_670);
    const DAWN: (u64, u64) = (22_330, 24_133);
    const NIGHT: f32 = 4.0;
    let mut at = day_time % 24_000;
    if at < 133 {
        at += 24_000;
    }
    let between = |(from, to): (u64, u64), a: f32, b: f32| {
        let part = u16::try_from(at - from).map_or(0.0, f32::from);
        let whole = u16::try_from(to - from).map_or(1.0, f32::from);
        a + (b - a) * part / whole
    };
    let level = match at {
        t if t < DUSK.0 => 15.0,
        t if t < DUSK.1 => between(DUSK, 15.0, NIGHT),
        t if t < DAWN.0 => NIGHT,
        _ => between(DAWN, NIGHT, 15.0),
    };
    let factor = if again { level / 15.0 } else { 1.0 };
    let thunder = weather.thunder() * weather.rain();
    let rain = (weather.rain() - thunder).max(0.0);
    let level = level + (WEATHER_LEVEL - level) * RAIN_ALPHA * rain;
    let level = level + (WEATHER_LEVEL - level) * THUNDER_ALPHA * thunder;
    let level = level * factor;
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "vanilla's cast of a float from 0 to 11"
    )]
    let darken = (15.0 - level) as u8;
    darken
}

/// The angle of the sun in degrees, 0 at noon.
pub(super) fn sun_angle(day_time: u64) -> f32 {
    let since = (day_time % 24_000 + 24_000 - NOON) % 24_000;
    let along = u16::try_from(since).map_or(0.0, f32::from) / 24_000.0;
    let [x1, y1, x2, y2] = SUN_EASE;
    let at = |a: f32, b: f32, t: f32| {
        let rest = 1.0 - t;
        3.0 * rest * rest * t * a + 3.0 * rest * t * t * b + t * t * t
    };
    let (mut low, mut high) = (0.0_f32, 1.0_f32);
    for _ in 0..24 {
        let mid = f32::midpoint(low, high);
        if at(x1, x2, mid) < along {
            low = mid;
        } else {
            high = mid;
        }
    }
    360.0 * at(y1, y2, low)
}

impl WorldChunks {
    /// Sets the time of day that light is read at.
    pub(crate) fn set_day_time(&mut self, day_time: u64) {
        self.live.day_time = day_time;
        // The Nether has no sky light to dim. ponytail: the End has some and no day; a world
        // does not know its dimension type here. Upgrade path: the timeline of the type.
        if self.settings.dimension.sky_light {
            let again = self.live.day_timeline && self.dimension_has_day();
            self.sky_darken = darkening(day_time, self.weather, again);
        }
    }

    /// Whether the world has the `day` timeline, of its dimension or of a test.
    pub(crate) fn has_day(&self) -> bool {
        self.live.day_timeline || self.dimension_has_day()
    }

    fn dimension_has_day(&self) -> bool {
        // ponytail: vanilla's dimensions without it, by name. Upgrade path: the timelines of
        // the dimension type.
        let kind = self.dimension_type();
        kind != DimensionType::THE_NETHER && kind != DimensionType::THE_END
    }
}

/// The `eyeblossom_open` track of the same timeline: from dusk until just before sunrise.
pub(super) fn eyeblossoms_open(day_time: u64) -> bool {
    (12_600..23_401).contains(&(day_time % 24_000))
}

#[cfg(test)]
mod darkening_tests {
    use orewyn_shared::world::weather::{Weather, WeatherLevels};

    use super::{darkening, eyeblossoms_open};

    #[test]
    fn eyeblossoms_are_open_from_dusk_to_dawn() {
        for (time, want) in [
            (12_599, false),
            (12_600, true),
            (23_400, true),
            (23_401, false),
            (24_000 + 18_000, true),
        ] {
            assert_eq!(eyeblossoms_open(time), want, "{time}");
        }
    }

    #[test]
    fn rain_and_thunder_dim_the_day_as_in_vanilla() {
        let weather = |thundering| Weather {
            raining: true,
            thundering,
            ..Weather::default()
        };
        let day = |w| darkening(6000, WeatherLevels::loaded(&w), false);
        assert_eq!((day(weather(false)), day(weather(true))), (3, 5));
    }

    /// The values of vanilla's `day` timeline.
    #[test]
    fn the_sky_is_dimmed_at_night() {
        for (time, want) in [
            (0, 0),
            (6000, 0),
            (12_769, 5),
            (18_000, 11),
            (24_000 + 6000, 0),
        ] {
            assert_eq!(
                darkening(time, WeatherLevels::default(), false),
                want,
                "{time}"
            );
        }
    }
}
