//! The weather timers, which vanilla keeps in `weather.dat`.

use crate::vanilla::worldgen::random::RandomSource;

/// `ServerLevel.RAIN_DELAY` and `THUNDER_DELAY`: ticks without rain or thunder.
const DELAY: (i32, i32) = (12_000, 180_000);
/// `ServerLevel.RAIN_DURATION`.
const RAIN_DURATION: (i32, i32) = (12_000, 24_000);
/// `ServerLevel.THUNDER_DURATION`.
const THUNDER_DURATION: (i32, i32) = (3_600, 15_600);

fn sample(random: &mut impl RandomSource, (min, max): (i32, i32)) -> i32 {
    random.next_int_between_inclusive(min, max)
}

/// The saved weather state.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Weather {
    /// Ticks for which the sky is held clear.
    pub clear_weather_time: i32,
    /// Ticks until rain starts or stops; 0 to draw a new time.
    pub rain_time: i32,
    /// Ticks until thunder starts or stops; 0 to draw a new time.
    pub thunder_time: i32,
    /// Whether it is meant to rain.
    pub raining: bool,
    /// Whether it is meant to thunder.
    pub thundering: bool,
}

impl Weather {
    /// One tick of the timers, while the rule `advance_weather` holds.
    pub fn advance(&mut self, random: &mut impl RandomSource) {
        if self.clear_weather_time > 0 {
            self.clear_weather_time -= 1;
            self.thunder_time = i32::from(!self.thundering);
            self.rain_time = i32::from(!self.raining);
            self.thundering = false;
            self.raining = false;
            return;
        }
        // Thunder draws before rain, so a seed gives the same weather as long
        // as this order holds.
        step(
            &mut self.thunder_time,
            &mut self.thundering,
            random,
            THUNDER_DURATION,
        );
        step(
            &mut self.rain_time,
            &mut self.raining,
            random,
            RAIN_DURATION,
        );
    }

    /// Ends rain and thunder, as after a skipped night. The clear time stays.
    pub fn reset(&mut self) {
        *self = Self {
            clear_weather_time: self.clear_weather_time,
            ..Self::default()
        };
    }

    /// Clears the sky for `duration` ticks, or for a drawn time.
    pub fn set_clear(&mut self, duration: Option<i32>, random: &mut impl RandomSource) {
        let clear = duration.unwrap_or_else(|| sample(random, DELAY));
        self.set(clear, 0, false, false);
    }

    /// Makes it rain for `duration` ticks, or for a drawn time.
    pub fn set_rain(&mut self, duration: Option<i32>, random: &mut impl RandomSource) {
        let time = duration.unwrap_or_else(|| sample(random, RAIN_DURATION));
        self.set(0, time, true, false);
    }

    /// Makes it thunder for `duration` ticks, or for a drawn time.
    pub fn set_thunder(&mut self, duration: Option<i32>, random: &mut impl RandomSource) {
        let time = duration.unwrap_or_else(|| sample(random, THUNDER_DURATION));
        self.set(0, time, true, true);
    }

    fn set(&mut self, clear: i32, time: i32, raining: bool, thundering: bool) {
        *self = Self {
            clear_weather_time: clear,
            rain_time: time,
            thunder_time: time,
            raining,
            thundering,
        };
    }
}

/// Counts one timer down; at zero the weather flips, and at the next tick a
/// new time is drawn.
fn step(time: &mut i32, on: &mut bool, random: &mut impl RandomSource, duration: (i32, i32)) {
    if *time > 0 {
        *time -= 1;
        if *time == 0 {
            *on = !*on;
        }
    } else {
        *time = sample(random, if *on { duration } else { DELAY });
    }
}
