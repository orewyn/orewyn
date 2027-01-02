//! The calls of the time of a world, on [`Ctx`].

use crate::ctx::Ctx;
use crate::error::Error;
use crate::handles::WorldHandle;
use crate::world::host::worlds::{manage, read};
use crate::world_settings::WorldClock;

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

    /// Runs the day of a world for this tick, at the rate of its clock. Call it in each tick
    /// that the day runs, such as while the game rule `advance_time` holds. A paused clock
    /// stands, and worlds that share a clock advance once a tick.
    ///
    /// Players hear the time once a second and count the day between. No event is raised.
    /// Needs `host:worlds/manage`.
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
}
