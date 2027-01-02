//! The calls of the world settings, on [`Ctx`].

use alloc::format;
use alloc::string::{String, ToString};
use core::fmt::Display;

use super::{Difficulty, WeatherTimers, WorldClock};
use crate::clients::GameMode;
use crate::ctx::Ctx;
use crate::display::Weather;
use crate::error::Error;
use crate::handles::WorldHandle;
use crate::position::spawn_of;
use crate::world::host::worlds::{manage, read};
use crate::{BlockPos, Rotation};

mod border;

fn unknown(what: &str, text: &str) -> Error {
    Error::new(format!("the host gave an unknown {what} `{text}`"))
}

impl Ctx {
    /// Sets the time of day in ticks, counted over all days: 0 is sunrise, 6000 noon.
    /// The game rule `advance_time` says whether it runs. Needs `host:worlds/manage`.
    ///
    /// # Errors
    ///
    /// When the handle is not a world.
    pub fn set_world_time(&mut self, world: WorldHandle, day_time: u64) -> Result<(), Error> {
        Ok(manage::set_time(world.to_wit(), day_time)?)
    }

    /// Runs the day of a world for this tick, at the rate of its clock: call it in each tick
    /// that the day runs, such as while the game rule `advance_time` holds. A paused clock
    /// stands. Players hear the time once a second and count the day between, and no event
    /// is raised. Worlds that share a clock advance once a tick. Needs `host:worlds/manage`.
    ///
    /// # Errors
    ///
    /// When the handle is not a world.
    pub fn run_world_time(&mut self, world: WorldHandle) -> Result<(), Error> {
        Ok(manage::run_time(world.to_wit())?)
    }

    /// Sets the ticks of day time that the clock of a world counts for each tick, from
    /// 0.00001 to 1000, as `/time rate` does. 1 is the usual day, 2 a day of half the
    /// length. It is saved with the world, and worlds of one save share it. Needs
    /// `host:worlds/manage`.
    ///
    /// # Errors
    ///
    /// When the handle is not a world or the rate is out of range.
    pub fn set_world_clock_rate(&mut self, world: WorldHandle, rate: f32) -> Result<(), Error> {
        Ok(manage::set_clock_rate(world.to_wit(), rate)?)
    }

    /// Pauses or resumes the clock of a world, as `/time pause` and `/time resume` do. A
    /// paused clock stands still until it is resumed, whatever `advance_time` says. It is
    /// saved with the world, and worlds of one save share it. Needs `host:worlds/manage`.
    ///
    /// # Errors
    ///
    /// When the handle is not a world.
    pub fn set_world_clock_paused(
        &mut self,
        world: WorldHandle,
        paused: bool,
    ) -> Result<(), Error> {
        Ok(manage::set_clock_paused(world.to_wit(), paused)?)
    }

    /// The dimension type of a world, such as `minecraft:the_nether`. Needs
    /// `host:worlds/read`.
    ///
    /// # Errors
    ///
    /// When the world has not started yet.
    pub fn dimension(&self, world: WorldHandle) -> Result<String, Error> {
        Ok(read::dimension(world.to_wit())?)
    }

    /// How the day clock of a world runs. Needs `host:worlds/read`.
    ///
    /// # Errors
    ///
    /// When the world has not started yet.
    pub fn world_clock(&self, world: WorldHandle) -> Result<WorldClock, Error> {
        let row = read::clock(world.to_wit())?;
        Ok(WorldClock {
            rate: row.rate,
            paused: row.paused,
        })
    }

    /// The weather of a world. Needs `host:worlds/read`.
    ///
    /// # Errors
    ///
    /// When the world has not started yet.
    pub fn weather(&self, world: WorldHandle) -> Result<Weather, Error> {
        let text = read::weather(world.to_wit())?;
        [Weather::Clear, Weather::Rain, Weather::Thunder]
            .into_iter()
            .find(|w| w.name() == text)
            .ok_or_else(|| unknown("weather", &text))
    }

    /// Sets the weather of a world for `ticks` ticks. 0 draws a length as `/weather`
    /// does. It runs on while the game rule `advance_weather` holds. Needs
    /// `host:worlds/manage`.
    ///
    /// # Errors
    ///
    /// When the handle is not a world.
    pub fn set_world_weather(
        &mut self,
        world: WorldHandle,
        weather: Weather,
        ticks: u32,
    ) -> Result<(), Error> {
        Ok(manage::set_weather(world.to_wit(), weather.name(), ticks)?)
    }

    /// How long the weather of a world lasts, such as the time that `/weather rain 100s` set.
    /// It is saved with the world. Needs `host:worlds/read`.
    ///
    /// # Errors
    ///
    /// When the world has not started yet.
    pub fn weather_timers(&self, world: WorldHandle) -> Result<WeatherTimers, Error> {
        let row = read::weather_timers(world.to_wit())?;
        let ticks = |t: u32| i32::try_from(t).unwrap_or(i32::MAX);
        Ok(WeatherTimers {
            clear_weather_time: ticks(row.clear_ticks),
            rain_time: ticks(row.rain_ticks),
            thunder_time: ticks(row.thunder_ticks),
            raining: row.raining,
            thundering: row.thundering,
        })
    }

    /// Sets how long the weather of a world lasts. A plugin that runs the weather itself
    /// writes what is left, so that it is saved with the world. A time below 0 counts as 0.
    /// `orewyn:world/settings-changed` is raised only when the rain or the thunder starts or
    /// stops. Needs `host:worlds/manage`.
    ///
    /// # Errors
    ///
    /// When the handle is not a world.
    pub fn set_world_weather_timers(
        &mut self,
        world: WorldHandle,
        timers: WeatherTimers,
    ) -> Result<(), Error> {
        let ticks = |t: i32| u32::try_from(t).unwrap_or(0);
        Ok(manage::set_weather_timers(
            world.to_wit(),
            ticks(timers.clear_weather_time),
            ticks(timers.rain_time),
            ticks(timers.thunder_time),
            timers.raining,
            timers.thundering,
        )?)
    }

    /// The difficulty of a world. Needs `host:worlds/read`.
    ///
    /// # Errors
    ///
    /// When the world has not started yet.
    pub fn difficulty(&self, world: WorldHandle) -> Result<Difficulty, Error> {
        let text = read::difficulty(world.to_wit())?;
        Difficulty::parse(&text).ok_or_else(|| unknown("difficulty", &text))
    }

    /// The local difficulty of the chunk at a position, whose `y` is not counted: 0 on peaceful, else
    /// 0.75 to 6.75. It grows with the days of the world, the moon and the time that players
    /// have stayed near the chunk. Needs `host:worlds/read`.
    ///
    /// # Errors
    ///
    /// When the chunk is not loaded, or the world has not started yet.
    pub fn local_difficulty(
        &self,
        world: WorldHandle,
        at: impl Into<BlockPos>,
    ) -> Result<f32, Error> {
        let BlockPos { x, z, .. } = at.into();
        Ok(read::local_difficulty(world.to_wit(), x, z)?)
    }

    /// Sets the difficulty of a world. A hardcore world stays hard. Needs
    /// `host:worlds/manage`.
    ///
    /// # Errors
    ///
    /// When the handle is not a world.
    pub fn set_difficulty(
        &mut self,
        world: WorldHandle,
        difficulty: Difficulty,
    ) -> Result<(), Error> {
        Ok(manage::set_difficulty(world.to_wit(), difficulty.name())?)
    }

    /// Sets the game mode of new players of the instance, as `/defaultgamemode` does.
    /// With `force-gamemode` the players who are online take it too. Needs
    /// `host:worlds/manage`.
    ///
    /// A default world that is stored in a folder keeps the mode over a restart. It then
    /// replaces the config's `gamemode`. Without such a world, or with a `read-only` one,
    /// the mode lasts until the instance stops.
    ///
    /// # Errors
    ///
    /// When the permission is missing.
    pub fn set_default_game_mode(&mut self, mode: GameMode) -> Result<(), Error> {
        Ok(manage::set_default_game_mode(mode.name())?)
    }

    /// The value of a game rule, such as `advance_time`: `true`, `false` or a number.
    /// Needs `host:worlds/read`.
    ///
    /// # Errors
    ///
    /// When there is no such rule, or the world has not started yet.
    pub fn game_rule(&self, world: WorldHandle, name: &str) -> Result<String, Error> {
        Ok(read::rule(world.to_wit(), name)?)
    }

    /// Sets a game rule to a `bool` or a number. Needs `host:worlds/manage`.
    ///
    /// # Errors
    ///
    /// When there is no such rule or the value does not fit it.
    pub fn set_game_rule(
        &mut self,
        world: WorldHandle,
        name: &str,
        value: impl Display,
    ) -> Result<(), Error> {
        Ok(manage::set_rule(world.to_wit(), name, &value.to_string())?)
    }

    /// Moves the spawn point of a world to `"x y z"`. A player who appears there looks to
    /// `rotation`. The world keeps both over a restart. Needs `host:worlds/manage`.
    ///
    /// # Errors
    ///
    /// When the position does not parse.
    pub fn set_world_spawn(
        &mut self,
        world: WorldHandle,
        position: &str,
        rotation: Rotation,
    ) -> Result<(), Error> {
        let (x, y, z) = spawn_of(position)?.ok_or_else(|| Error::new("a position is `x y z`"))?;
        let Rotation { yaw, pitch } = rotation;
        Ok(manage::set_spawn(world.to_wit(), x, y, z, yaw, pitch)?)
    }
}
