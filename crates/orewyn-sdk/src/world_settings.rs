//! The settings of a world: its time, weather, difficulty, game rules, border and spawn
//! point.
//!
//! A change applies at the end of the tick, and a read gives what the world had at the start
//! of the tick. Calls on a world that this tick creates apply before any player sees it, so
//! a match world starts with its own settings. Each change raises
//! `orewyn:world/settings-changed`.
//!
//! ```
//! use orewyn::prelude::*;
//!
//! # #[cfg(any(feature = "world-plugin", feature = "stateful-world-plugin"))]
//! fn arena(ctx: &mut Ctx) -> Result<WorldHandle, Error> {
//!     let world = ctx.create_world("example:match-1", "0.5 65 0.5")?;
//!     ctx.set_world_time(world, 6000)?;
//!     ctx.set_game_rule(world, "advance_time", false)?;
//!     ctx.set_border_size(world, 100.0, 0)?;
//!     ctx.set_border_size(world, 20.0, 20 * 300)?;
//!     Ok(world)
//! }
//! # #[cfg(any(feature = "world-plugin", feature = "stateful-world-plugin"))]
//! # const _: fn(&mut Ctx) -> Result<WorldHandle, Error> = arena;
//! ```

use crate::Vec3;

/// How long the weather of a world lasts, in ticks: the timers that vanilla saves.
/// [`Weather::advance`](crate::chunks::weather::Weather::advance) counts them down as vanilla
/// does, for a plugin that runs the weather itself.
pub use orewyn_shared::world::weather::Weather as WeatherTimers;
/// How hard a world is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Difficulty {
    /// No hunger loss, and mobs deal no damage.
    Peaceful,
    /// Reduced damage.
    Easy,
    /// The reference numbers.
    Normal,
    /// Increased damage, and starvation kills.
    Hard,
}

impl Difficulty {
    const ALL: [Self; 4] = [Self::Peaceful, Self::Easy, Self::Normal, Self::Hard];

    /// The name the host takes.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Peaceful => "peaceful",
            Self::Easy => "easy",
            Self::Normal => "normal",
            Self::Hard => "hard",
        }
    }

    /// The difficulty with this name.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|d| d.name() == name)
    }
}

/// How the day clock of a world runs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WorldClock {
    /// Ticks of day time for each tick of the world.
    pub rate: f32,
    /// Whether the clock stands still.
    pub paused: bool,
}

/// The world border as it is now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WorldBorder {
    /// The centre. Its `y` is 0.
    pub center: Vec3,
    /// The width now.
    pub size: f64,
    /// The width that a change ends at. It is the width now if the width holds.
    pub target_size: f64,
    /// Ticks until a change ends. It is 0 if the width holds.
    pub ticks_left: u64,
    /// What the border does past it, and when it warns.
    pub harm: BorderHarm,
}

/// What the border does to a player past it, and when it warns one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BorderHarm {
    /// Damage for each block and second past the safe zone.
    pub damage_per_block: f64,
    /// Blocks past the border that do no harm.
    pub safe_zone: f64,
    /// The screen turns red this many blocks from the border.
    pub warning_blocks: u32,
    /// The screen turns red this many ticks before a shrinking border arrives.
    pub warning_ticks: u32,
}

#[cfg(orewyn_worlds)]
mod calls;
