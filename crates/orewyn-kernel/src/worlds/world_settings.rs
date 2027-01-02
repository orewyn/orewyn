//! The settings of worlds that plugins read and set: the time, weather, difficulty, game
//! rules, border and spawn point
//! ([ADR-0367](../../../../docs/adr/ADR-0367-plugins-set-the-settings-of-a-world.md)).

use std::collections::BTreeMap;

use crate::kernel::ticking::InstanceOp;
use crate::kernel::ticking::TickChange;
use crate::model::Difficulty;
use crate::model::time::WorldTime;
use orewyn_contracts::contracts::Handle;
use orewyn_shared::world::border::Border;
use orewyn_shared::world::game_rules::{GameRule, GameRules, RuleValue};
use orewyn_shared::world::weather::{Weather, WeatherLevels};

use super::table::Table;
use super::{Op, Sender, Worlds, lock_err};

/// What the kernel holds of one world, as of its last tick.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WorldState {
    /// The game rules.
    pub rules: GameRules,
    /// The difficulty.
    pub difficulty: Difficulty,
    /// The weather timers.
    pub weather: Weather,
    /// How hard it rains and thunders now.
    pub levels: WeatherLevels,
    /// The world border.
    pub border: Border,
    /// Whether spawn protection applies.
    pub overworld: bool,
}

/// The kind of weather that a plugin sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WeatherKind {
    /// No rain.
    Clear,
    /// Rain without thunder.
    Rain,
    /// Rain and thunder.
    Thunder,
}

/// One setting that a plugin sets, checked before it is queued.
#[derive(Debug, Clone, Copy)]
pub enum Setting {
    /// The time of day, counted over all days.
    Time(u64),
    /// The day runs for this tick, at the rate of the clock.
    RunDay,
    /// The ticks of day time that the clock counts for each tick.
    ClockRate(f32),
    /// Whether the clock stands still.
    ClockPaused(bool),
    /// The weather, and for how many ticks; `None` draws a length.
    Weather(WeatherKind, Option<i32>),
    /// The weather timers as a whole.
    WeatherTimers(Weather),
    /// The difficulty.
    Difficulty(Difficulty),
    /// A game rule with a value that fits it.
    Rule(GameRule, RuleValue),
    /// The centre of the border.
    BorderCenter(f64, f64),
    /// The width of the border, and over how many ticks it gets there.
    BorderSize(f64, i64),
    /// What the border does to players past it, and when it warns them.
    BorderHarm {
        /// Damage for each block and second.
        damage_per_block: f64,
        /// Blocks past the border that do no harm.
        safe_zone: f64,
        /// Warning distance in blocks.
        warning_blocks: i32,
        /// Warning time in ticks.
        warning_time: i32,
    },
    /// The spawn point, and the yaw and pitch of a player there.
    Spawn((f64, f64, f64), [f32; 2]),
}

/// What plugins read of the day clock and the dimension of a world.
#[derive(Debug, Clone, Default)]
pub struct WorldClock {
    /// Ticks that the world has run.
    pub game: u64,
    /// The time of day over all days.
    pub day: u64,
    /// Ticks of day time for each tick of the world.
    pub rate: f32,
    /// Whether the clock stands still.
    pub paused: bool,
    /// The ID of the dimension type.
    pub dimension: String,
}

impl Worlds {
    /// The ID of the world of a handle. A world that this tick creates counts: the changes
    /// apply in the order asked, so what names it comes after the create.
    ///
    /// # Errors
    ///
    /// The handle is not a world that is loaded or asked for.
    pub(crate) fn known_world(&self, world: Handle) -> Result<String, String> {
        let id = self.world_id(world)?;
        let known = self.row(&id).is_some()
            || self
                .queue
                .lock()
                .map_err(|_| lock_err())?
                .coming(&id)
                .is_some();
        if known {
            Ok(id)
        } else {
            Err("unavailable in this world: it is not loaded".to_owned())
        }
    }

    /// Asks to set a setting of a world, at the end of the tick.
    ///
    /// # Errors
    ///
    /// The handle is not a world.
    pub fn change_setting(
        &self,
        by: &Sender<'_>,
        world: Handle,
        setting: Setting,
    ) -> Result<(), String> {
        let world = self.known_world(world)?;
        self.push(by, Op::Setting { world, setting })
    }

    /// Changes the game mode of new players, at the end of the tick.
    ///
    /// # Errors
    ///
    /// The change cannot be queued.
    pub fn set_default_game_mode(
        &self,
        by: &Sender<'_>,
        mode: crate::model::GameMode,
    ) -> Result<(), String> {
        self.push(by, Op::DefaultGameMode(mode))
    }

    /// Asks to change the ticks of the instance, at the end of the tick.
    ///
    /// # Errors
    ///
    /// The queue of this tick cannot take it.
    pub fn change_ticks(&self, by: &Sender<'_>, change: TickChange) -> Result<(), String> {
        self.operate(by, InstanceOp::Ticks(change))
    }

    /// Asks for a change of the instance, which applies at the end of the phase of the tick.
    ///
    /// # Errors
    ///
    /// The plugin asked for too much in this tick.
    pub fn operate(&self, by: &Sender<'_>, op: InstanceOp) -> Result<(), String> {
        self.push(by, Op::Instance(op))
    }

    /// Publishes the settings of a world.
    pub(crate) fn publish_state(&self, id: &str, state: &WorldState) {
        if let Ok(mut all) = self.states.write()
            && all.get(id) != Some(state)
        {
            all.insert(id.to_owned(), *state);
        }
    }

    /// The settings of a world, from its first tick on.
    ///
    /// # Errors
    ///
    /// The handle is not a world that has run a tick.
    pub fn state_of(&self, world: Handle) -> Result<WorldState, String> {
        self.started(world, &self.states)
    }

    /// What `table` holds of the world of a handle, from its first tick on.
    fn started<T: Clone>(
        &self,
        world: Handle,
        table: &Table<BTreeMap<String, T>>,
    ) -> Result<T, String> {
        let id = self.world_id(world)?;
        let all = table.read().map_err(|_| lock_err())?;
        all.get(&id)
            .cloned()
            .ok_or_else(|| format!("`{id}` has not started yet"))
    }

    /// Publishes the day clock and the dimension type of a world, each tick.
    pub(crate) fn publish_clock(&self, id: &str, time: &WorldTime, dimension: &str) {
        let Ok(mut all) = self.clocks.write() else {
            return;
        };
        let (game, day, rate, paused) = (time.game, time.day, time.rate, time.paused);
        let same = |old: &WorldClock| {
            (old.game, old.day) == (game, day)
                && (old.rate.to_bits(), old.paused) == (rate.to_bits(), paused)
                && old.dimension == dimension
        };
        if all.get(id).is_some_and(same) {
            return;
        }
        if let Some(old) = all.get_mut(id) {
            (old.game, old.day, old.rate, old.paused) = (game, day, rate, paused);
            if old.dimension != dimension {
                dimension.clone_into(&mut old.dimension);
            }
        } else {
            let clock = WorldClock {
                game,
                day,
                rate,
                paused,
                dimension: dimension.to_owned(),
            };
            all.insert(id.to_owned(), clock);
        }
    }

    /// The day clock and the dimension type of a world, from its first tick on.
    ///
    /// # Errors
    ///
    /// The handle is not a world that has run a tick.
    pub fn clock_of(&self, world: Handle) -> Result<WorldClock, String> {
        self.started(world, &self.clocks)
    }

    /// Drops what was published about a world that unloaded.
    pub(crate) fn drop_state(&self, id: &str) {
        if let Ok(mut all) = self.states.write() {
            all.remove(id);
        }
        if let Ok(mut times) = self.clocks.write() {
            times.remove(id);
        }
        if let Ok(mut forced) = self.forced.write() {
            forced.remove(id);
        }
    }
}
