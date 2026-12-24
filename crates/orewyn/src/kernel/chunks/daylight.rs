//! The dimming of the sky light over the day and by the weather.

use orewyn_shared::world::weather::WeatherLevels;

/// The sky light level that rain and thunder pull towards, and how hard: vanilla's weather
/// layers of the environment attribute `sky_light_level`.
const WEATHER_LEVEL: f32 = 4.0;
const RAIN_ALPHA: f32 = 0.312_5;
const THUNDER_ALPHA: f32 = 0.527_343_75;

/// How much the sky light is dimmed at a time of day: the `sky_light_level` track of vanilla's
/// `day` timeline, which multiplies 15 by 1 in the day and by 4 / 15 at night.
pub(super) fn darkening(day_time: u64, weather: WeatherLevels) -> u8 {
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
    let thunder = weather.thunder() * weather.rain();
    let rain = (weather.rain() - thunder).max(0.0);
    let level = level + (WEATHER_LEVEL - level) * RAIN_ALPHA * rain;
    let level = level + (WEATHER_LEVEL - level) * THUNDER_ALPHA * thunder;
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "vanilla's cast of a float from 0 to 11"
    )]
    let darken = (15.0 - level) as u8;
    darken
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
        let day = |w| darkening(6000, WeatherLevels::loaded(&w));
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
            assert_eq!(darkening(time, WeatherLevels::default()), want, "{time}");
        }
    }
}
