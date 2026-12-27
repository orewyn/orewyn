//! The environment of a test: its settings are made when a run starts, and those from
//! before are put back when it ends or is stopped
//! ([ADR-0449](../../../../../docs/adr/ADR-0449-test-environments-hold-for-one-run.md)).

use crate::kernel::tick::State;
use crate::kernel::worlds::{Setting, WeatherKind};
use crate::model::{TestCondition, TestWeather};

/// How long the weather of an environment holds, as vanilla sets it.
const WEATHER_TICKS: i32 = 100_000;

/// One thing to do when a run ends.
#[derive(Debug, Clone)]
pub(super) enum Undo {
    /// Puts a setting of the world back.
    Setting(Setting),
    /// Runs the teardown function.
    Function(String),
    /// Puts back whether the world has the `day` timeline on top of its own.
    DayTimeline(bool),
}

impl State {
    /// Sets what `conditions` ask of `world` and returns what ends it, newest first.
    pub(super) fn apply_environment(
        &mut self,
        world: &str,
        conditions: &[TestCondition],
    ) -> Vec<Undo> {
        let mut undo = Vec::new();
        for condition in conditions {
            let done = match condition {
                &TestCondition::Rule(rule, value) => {
                    let before = self.rules_of(world).value(rule);
                    self.set_for_run(
                        world,
                        Setting::Rule(rule, before),
                        Setting::Rule(rule, value),
                    )
                }
                &TestCondition::Time(day) => {
                    let before = self.time_of(world).day;
                    self.set_for_run(world, Setting::Time(before), Setting::Time(day))
                }
                &TestCondition::Weather(weather) => {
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
                    self.set_for_run(
                        world,
                        Setting::Weather(now, Some(WEATHER_TICKS)),
                        Setting::Weather(asked, Some(WEATHER_TICKS)),
                    )
                }
                &TestCondition::Difficulty(difficulty) => {
                    let before = self.difficulty_of(world);
                    self.set_for_run(
                        world,
                        Setting::Difficulty(before),
                        Setting::Difficulty(difficulty),
                    )
                }
                TestCondition::Functions { setup, teardown } => {
                    if let Some(id) = setup {
                        self.run_server_function(world, id);
                    }
                    let Some(id) = teardown else { continue };
                    Undo::Function(id.clone())
                }
                TestCondition::DayTimeline => Undo::DayTimeline(self.set_day_timeline(world, true)),
            };
            undo.insert(0, done);
        }
        undo
    }

    fn set_for_run(&mut self, world: &str, before: Setting, after: Setting) -> Undo {
        self.apply_setting(world, after);
        Undo::Setting(before)
    }

    /// Returns what it was before.
    fn set_day_timeline(&mut self, world: &str, on: bool) -> bool {
        self.chunks
            .get_mut(world)
            .is_some_and(|c| std::mem::replace(&mut c.live.day_timeline, on))
    }

    pub(super) fn restore_environment(&mut self, world: &str, undo: Vec<Undo>) {
        for one in undo {
            match one {
                Undo::Setting(setting) => self.apply_setting(world, setting),
                Undo::Function(id) => self.run_server_function(world, &id),
                Undo::DayTimeline(before) => {
                    self.set_day_timeline(world, before);
                }
            }
        }
    }
}
