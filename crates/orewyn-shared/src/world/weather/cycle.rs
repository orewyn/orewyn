//! The weather timers, which vanilla keeps in `weather.dat`.

use crate::world::ticks::TickRandom;

/// Ticks without rain or thunder, the ranges of vanilla.
const DELAY: (i32, i32) = (12_000, 180_000);
/// Ticks of rain, the range of vanilla.
const RAIN_DURATION: (i32, i32) = (12_000, 24_000);
/// Ticks of thunder, the range of vanilla.
const THUNDER_DURATION: (i32, i32) = (3_600, 15_600);

fn sample(random: &mut TickRandom, (min, max): (i32, i32)) -> i32 {
    random.next_between(min, max)
}

/// The saved weather state.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Weather {
    /// Ticks for which the sky is held clear.
    pub clear_weather_time: i32,
    /// Ticks until rain starts or stops. The value 0 means that a new time is drawn.
    pub rain_time: i32,
    /// Ticks until thunder starts or stops. The value 0 means that a new time is drawn.
    pub thunder_time: i32,
    /// Whether it is meant to rain.
    pub raining: bool,
    /// Whether it is meant to thunder.
    pub thundering: bool,
}

impl Weather {
    /// One tick of the timers, while the rule `advance_weather` holds.
    pub fn advance(&mut self, random: &mut TickRandom) {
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
    pub fn set_clear(&mut self, duration: Option<i32>, random: &mut TickRandom) {
        let clear = duration.unwrap_or_else(|| sample(random, DELAY));
        self.set(clear, 0, false, false);
    }

    /// Makes it rain for `duration` ticks, or for a drawn time.
    pub fn set_rain(&mut self, duration: Option<i32>, random: &mut TickRandom) {
        let time = duration.unwrap_or_else(|| sample(random, RAIN_DURATION));
        self.set(0, time, true, false);
    }

    /// Makes it thunder for `duration` ticks, or for a drawn time.
    pub fn set_thunder(&mut self, duration: Option<i32>, random: &mut TickRandom) {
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

/// Counts one timer down. At zero the weather flips, and at the next tick a new time is drawn.
fn step(time: &mut i32, on: &mut bool, random: &mut TickRandom, duration: (i32, i32)) {
    if *time > 0 {
        *time -= 1;
        if *time == 0 {
            *on = !*on;
        }
    } else {
        *time = sample(random, if *on { duration } else { DELAY });
    }
}
