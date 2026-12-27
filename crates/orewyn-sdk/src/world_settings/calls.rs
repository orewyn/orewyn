//! The calls of the world settings, on [`Ctx`].

use alloc::format;
use alloc::string::{String, ToString};
use core::fmt::Display;

use super::{BorderHarm, Difficulty, WorldBorder, WorldClock};
use crate::BlockPos;
use crate::Vec3;
use crate::clients::GameMode;
use crate::ctx::Ctx;
use crate::display::Weather;
use crate::error::Error;
use crate::handles::WorldHandle;
use crate::position::spawn_of;
use crate::world::host::worlds::{manage, read};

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

    /// The world border. Needs `host:worlds/read`.
    ///
    /// # Errors
    ///
    /// When the world has not started yet.
    pub fn world_border(&self, world: WorldHandle) -> Result<WorldBorder, Error> {
        let b = read::border(world.to_wit())?;
        Ok(WorldBorder {
            center: Vec3::new(b.center_x, 0.0, b.center_z),
            size: b.size,
            target_size: b.target_size,
            ticks_left: u64::try_from(b.ticks_left).unwrap_or(0),
            harm: BorderHarm {
                damage_per_block: b.damage_per_block,
                safe_zone: b.safe_zone,
                warning_blocks: u32::try_from(b.warning_blocks).unwrap_or(0),
                warning_ticks: u32::try_from(b.warning_ticks).unwrap_or(0),
            },
        })
    }

    /// Moves the centre of the world border. Needs `host:worlds/manage`.
    ///
    /// # Errors
    ///
    /// When the centre is too far out.
    pub fn set_border_center(
        &mut self,
        world: WorldHandle,
        center: impl Into<Vec3>,
    ) -> Result<(), Error> {
        let Vec3 { x, z, .. } = center.into();
        Ok(manage::set_border_center(world.to_wit(), x, z)?)
    }

    /// Changes the width of the world border over `ticks` ticks. 0 is at once. Needs
    /// `host:worlds/manage`.
    ///
    /// # Errors
    ///
    /// When the width is under 1 or over vanilla's largest.
    pub fn set_border_size(
        &mut self,
        world: WorldHandle,
        size: f64,
        ticks: u64,
    ) -> Result<(), Error> {
        Ok(manage::set_border_size(world.to_wit(), size, ticks)?)
    }

    /// Sets what the world border does past it and when it warns. Needs
    /// `host:worlds/manage`.
    ///
    /// # Errors
    ///
    /// When a number is negative.
    pub fn set_border_harm(&mut self, world: WorldHandle, harm: BorderHarm) -> Result<(), Error> {
        Ok(manage::set_border_harm(
            world.to_wit(),
            harm.damage_per_block,
            harm.safe_zone,
            harm.warning_blocks,
            harm.warning_ticks,
        )?)
    }

    /// Moves the spawn point of a world to `"x y z"`. Needs `host:worlds/manage`.
    ///
    /// # Errors
    ///
    /// When the position does not parse.
    pub fn set_world_spawn(&mut self, world: WorldHandle, position: &str) -> Result<(), Error> {
        let (x, y, z) = spawn_of(position)?.ok_or_else(|| Error::new("a position is `x y z`"))?;
        Ok(manage::set_spawn(world.to_wit(), x, y, z)?)
    }
}
