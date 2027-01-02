//! The kernel's side of the settings of worlds: applies what plugins set, tells plugins of a
//! change, publishes what they read and forgets the settings of a world that unloaded
//! ([ADR-0367](../../../docs/adr/ADR-0367-plugins-set-the-settings-of-a-world.md)).

use crate::kernel::blocks::protect::overworld;
use orewyn_shared::world::ticks::TickRandom;
use orewyn_shared::world::weather::Weather;
use std::sync::Arc;

use crate::kernel::commands::wrap;
use crate::kernel::tick::State;
use crate::kernel::worlds::{Setting, WeatherKind, WorldState};

/// The event of a setting of a world being set.
pub const SETTINGS_CHANGED: &str = "orewyn:world/settings-changed";
/// Keeps the drawn lengths apart from the other draws of a tick.
const SALT: u64 = 0x520;

impl State {
    /// Tells plugins that `what` of a world was set. What they read is published first, so a
    /// handler of the event reads the new value.
    pub(crate) fn settings_changed(&mut self, world: &str, what: &str) {
        self.publish_settings(world);
        let handle = self.handles.ensure_world(world);
        self.raise(SETTINGS_CHANGED, handle, world, what);
    }

    /// Applies one setting that a plugin asked for. A world that is gone takes none.
    pub(crate) fn apply_setting(&mut self, world: &str, setting: Setting) {
        if self.worlds.row(world).is_none() {
            return;
        }
        match setting {
            Setting::Time(day) => self.set_day_time(world, day),
            Setting::RunDay => self.run_day(world),
            Setting::ClockRate(rate) => self.change_clock(world, |time| time.rate = rate),
            Setting::ClockPaused(paused) => self.change_clock(world, |time| time.paused = paused),
            Setting::Weather(kind, ticks) => {
                let mut random = TickRandom::new(&[self.tick, SALT]);
                self.set_weather(world, kind, ticks, &mut random);
            }
            Setting::WeatherTimers(timers) => self.set_weather_timers(world, timers),
            Setting::Difficulty(difficulty) => self.set_difficulty(world, difficulty),
            Setting::Rule(rule, value) => {
                if let Err(e) = self.set_rule(world, rule, value) {
                    tracing::warn!(
                        minecraft.world.id = %world,
                        exception.message = %e,
                        "a plugin's game rule was not set"
                    );
                }
            }
            Setting::BorderCenter(x, z) => {
                let mut border = self.border_of(world);
                border.set_center(x, z);
                self.set_border(world, border);
            }
            Setting::BorderSize(size, ticks) => {
                let mut border = self.border_of(world);
                if ticks == 0 {
                    border.set_size(size);
                } else {
                    border.lerp_size(border.size(), size, ticks);
                }
                self.set_border(world, border);
            }
            Setting::BorderHarm {
                damage_per_block,
                safe_zone,
                warning_blocks,
                warning_time,
            } => {
                let mut border = self.border_of(world);
                border.damage_per_block = damage_per_block;
                border.safe_zone = safe_zone;
                border.warning_blocks = warning_blocks;
                border.warning_time = warning_time;
                self.set_border(world, border);
            }
            Setting::Spawn(spawn, rotation) => self.set_world_spawn(world, spawn, rotation),
        }
    }

    /// Sets the weather of a world, as `/weather` does.
    pub(crate) fn set_weather(
        &mut self,
        world: &str,
        kind: WeatherKind,
        ticks: Option<i32>,
        random: &mut TickRandom,
    ) {
        let weather = self.weather_of(world);
        match kind {
            WeatherKind::Clear => weather.set_clear(ticks, random),
            WeatherKind::Rain => weather.set_rain(ticks, random),
            WeatherKind::Thunder => weather.set_thunder(ticks, random),
        }
        self.settings_changed(world, "weather");
    }

    /// Writes the weather timers of a world. Only a change of the rain or the thunder is told:
    /// a timer that a plugin counts down is time that passes
    /// ([ADR-0760](../../../docs/adr/ADR-0760-plugins-read-and-set-the-weather-timers.md)).
    fn set_weather_timers(&mut self, world: &str, timers: Weather) {
        let weather = self.weather_of(world);
        let changed = (weather.raining, weather.thundering) != (timers.raining, timers.thundering);
        *weather = timers;
        if changed {
            self.settings_changed(world, "weather");
        }
    }

    /// Moves the spawn point of a world.
    pub(crate) fn set_world_spawn(
        &mut self,
        world: &str,
        spawn: (f64, f64, f64),
        [yaw, pitch]: [f32; 2],
    ) {
        // As vanilla keeps them.
        let rotation = [wrap(f64::from(yaw)), pitch.clamp(-90.0, 90.0)];
        // A spawn point that is set in the game spreads players, as vanilla does.
        Arc::make_mut(&mut self.player_settings)
            .pinned_spawns
            .remove(world);
        self.worlds.set_spawn(world, spawn, rotation);
        self.commands.spawns.set(world, spawn, rotation);
        self.keep_world_spawn(world, spawn, rotation);
        self.settings_changed(world, "spawn");
    }

    /// Has what keeps a world keep its spawn point: the record of a saved world, and storage.
    fn keep_world_spawn(&mut self, world: &str, spawn: (f64, f64, f64), rotation: [f32; 2]) {
        let recorded = match self.templates.saved.as_mut() {
            Some(saved) => saved.set_spawn(world, spawn.into(), rotation),
            None => Ok(()),
        };
        let stored = match self.chunks.get(world) {
            Some(chunks) => chunks.keep_spawn(spawn, rotation),
            None => Ok(()),
        };
        if let Err(e) = recorded.and(stored) {
            tracing::warn!(
                minecraft.world.id = %world,
                exception.message = %e,
                "the spawn point was not saved"
            );
        }
    }

    /// Publishes what plugins read of a world.
    pub(crate) fn publish_settings(&mut self, world: &str) {
        let state = WorldState {
            rules: self.rules_of(world),
            difficulty: self.difficulty_of(world),
            weather: *self.weather_of(world),
            levels: self.weather_levels(world),
            border: self.border_of(world),
            overworld: self.chunks.get(world).is_some_and(overworld),
        };
        self.worlds.publish_state(world, &state);
    }

    /// Drops the settings of a temporary world that unloaded, so that a new world with its
    /// ID starts afresh.
    pub(crate) fn forget_settings(&mut self, world: &str) {
        self.rules.forget(world);
        self.clocks.forget(world);
        self.borders.forget(world);
        self.weather.forget(world);
        self.worlds.drop_state(world);
    }
}
