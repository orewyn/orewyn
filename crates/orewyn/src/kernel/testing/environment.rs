//! The environment of a test: its settings are made when a run starts, and those from
//! before are put back when it ends or is stopped
//! ([ADR-0449](../../../../../docs/adr/ADR-0449-test-environments-hold-for-one-run.md)).

use crate::kernel::tick::State;
use crate::kernel::worlds::{Setting, WeatherKind};
use crate::model::{TestCondition, TestWeather};

/// How long the weather of an environment holds, as vanilla sets it.
const WEATHER_TICKS: i32 = 100_000;

impl State {
    /// Sets what `conditions` ask of `world` and returns what puts it back, newest first.
    pub(super) fn apply_environment(
        &mut self,
        world: &str,
        conditions: &[TestCondition],
    ) -> Vec<Setting> {
        let mut restore = Vec::new();
        for &condition in conditions {
            let (before, after) = match condition {
                TestCondition::Rule(rule, value) => (
                    Setting::Rule(rule, self.rules_of(world).value(rule)),
                    Setting::Rule(rule, value),
                ),
                TestCondition::Time(day) => {
                    (Setting::Time(self.time_of(world).day), Setting::Time(day))
                }
                TestCondition::Weather(weather) => {
                    let now = *self.weather_of(world);
                    let now = match (now.thundering, now.raining) {
                        (true, _) => WeatherKind::Thunder,
                        (false, true) => WeatherKind::Rain,
                        (false, false) => WeatherKind::Clear,
                    };
                    let asked = match weather {
                        TestWeather::Clear => WeatherKind::Clear,
                        TestWeather::Rain => WeatherKind::Rain,
                        TestWeather::Thunder => WeatherKind::Thunder,
                    };
                    (
                        Setting::Weather(now, Some(WEATHER_TICKS)),
                        Setting::Weather(asked, Some(WEATHER_TICKS)),
                    )
                }
                TestCondition::Difficulty(difficulty) => (
                    Setting::Difficulty(self.difficulty_of(world)),
                    Setting::Difficulty(difficulty),
                ),
            };
            self.apply_setting(world, after);
            restore.insert(0, before);
        }
        restore
    }

    pub(super) fn restore_environment(&mut self, world: &str, restore: Vec<Setting>) {
        for setting in restore {
            self.apply_setting(world, setting);
        }
    }
}
