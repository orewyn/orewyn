//! The weather: read from the save the first time a world needs it, ticked
//! while `advance_weather` holds, shown to the players of each world with a sky
//! and saved ([ADR-0288](../../../docs/adr/ADR-0288-the-kernel-ticks-the-weather.md)).

use std::collections::{BTreeMap, BTreeSet};

use crate::model::{PlayerCommand, WeatherShown};
use orewyn_shared::world::DimensionType;
use orewyn_shared::world::ticks::TickRandom;
use orewyn_shared::world::weather::{Weather, WeatherChange, WeatherLevels, has_weather, tick};

use crate::kernel::chunks::WorldChunks;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// How often the weather is saved, vanilla's autosave interval.
const SAVE_EVERY: u64 = 6000;
/// Keeps the draws of the weather apart from those of the block ticks.
const SALT: u64 = 0x5EA7;

/// The weather of the worlds.
#[derive(Debug, Default)]
pub(crate) struct WorldWeather {
    /// The timers, by the ID of what keeps them: a world's own, or its save's.
    saved: BTreeMap<String, Weather>,
    /// The levels of each world that has a sky.
    levels: BTreeMap<String, WeatherLevels>,
    /// The bolts of lightning and the skeleton traps.
    pub(crate) lightning: crate::kernel::lightning::Lightning,
    /// The world whose weather each player was last told. Taking a player out
    /// tells it again, as after its client built the level anew.
    pub(crate) shown: BTreeMap<EntityId, String>,
}

impl WorldWeather {
    /// Drops the weather of a world that keeps its own.
    pub(crate) fn forget(&mut self, world: &str) {
        self.saved.remove(world);
        self.levels.remove(world);
    }
}

impl State {
    fn weather_id(&self, world: &str) -> String {
        let slot = self.commands.weather.get(world);
        slot.map_or_else(|| world.to_owned(), |s| s.id.clone())
    }

    /// The weather timers of a world, read from its save the first time.
    pub(crate) fn weather_of(&mut self, world: &str) -> &mut Weather {
        let id = self.weather_id(world);
        let slot = self.commands.weather.get(world);
        self.weather.saved.entry(id).or_insert_with(|| {
            slot.map(|s| s.saved.read())
                .transpose()
                .unwrap_or_else(|e| {
                    tracing::warn!(
                        minecraft.world.id = %world,
                        exception.message = %e,
                        "the weather was not read"
                    );
                    None
                })
                .flatten()
                .unwrap_or_default()
        })
    }

    /// How hard it rains and thunders in a world.
    pub(crate) fn weather_levels(&self, world: &str) -> WeatherLevels {
        self.weather.levels.get(world).copied().unwrap_or_default()
    }

    /// Whether it rains in a world, as far as the rules care.
    pub(crate) fn raining(&self, world: &str) -> bool {
        self.weather_levels(world).is_raining()
    }

    /// Whether the dimension of a world has weather.
    // ponytail: only the Nether's ceiling is known by its ID. Upgrade path: `has_ceiling` of
    // the dimension type, once a custom dimension needs it.
    fn has_sky(&self, world: &str) -> bool {
        self.chunks.get(world).is_some_and(|c| {
            let kind = orewyn_shared::world::behaviour::BlockView::dimension_type(c);
            has_weather(
                c.has_sky_light(),
                kind == DimensionType::THE_NETHER,
                kind == DimensionType::THE_END,
            )
        })
    }

    /// Ticks the timers of each save once and fades the levels of each world.
    pub(crate) fn tick_weather(&mut self) {
        let mut ticked = BTreeSet::new();
        for (index, world) in (0_u64..).zip(self.worlds.list()) {
            if !self.has_sky(&world) {
                continue;
            }
            let id = self.weather_id(&world);
            let rules = self.rules_of(&world);
            let mut weather = *self.weather_of(&world);
            let mut levels = *self
                .weather
                .levels
                .entry(world.clone())
                .or_insert_with(|| WeatherLevels::loaded(&weather));
            let seed = self.chunks.get(&world).map_or(0, WorldChunks::seed);
            // With `vanilla:daylight` off, weather only fades to what was set.
            let natural = self.cfg.parts.on(orewyn_contracts::Part::Daylight);
            let change = if self.ticking.stands() {
                WeatherChange::default()
            } else if ticked.insert(id.clone()) && natural {
                let mut random = TickRandom::new(&[seed.cast_unsigned(), SALT, index, self.tick]);
                let change = tick(&mut weather, &mut levels, &rules, &mut random);
                self.weather.saved.insert(id, weather);
                change
            } else {
                levels.fade(&weather)
            };
            self.weather.levels.insert(world.clone(), levels);
            // The clocks published the levels of the tick before.
            self.publish_settings(&world);
            if let Some(chunks) = self.chunks.get_mut(&world) {
                chunks.set_weather(levels);
            }
            self.show_change(&world, change, levels);
        }
        self.show_newcomers();
        if self.autosaves() && self.tick.is_multiple_of(SAVE_EVERY) {
            self.save_weather();
        }
    }

    /// Tells the players who already see a world's weather how it moved.
    fn show_change(&mut self, world: &str, change: WeatherChange, levels: WeatherLevels) {
        let mut told = Vec::new();
        if let Some(on) = change.raining {
            // The client sets the levels itself when rain starts or stops.
            told.push(WeatherShown::Raining(on));
            told.push(WeatherShown::Rain(levels.rain()));
            told.push(WeatherShown::Thunder(levels.thunder()));
        } else {
            told.extend(change.rain_level.map(WeatherShown::Rain));
            told.extend(change.thunder_level.map(WeatherShown::Thunder));
        }
        if told.is_empty() {
            return;
        }
        let players: Vec<EntityId> = self
            .weather
            .shown
            .iter()
            .filter(|(p, w)| *w == world && self.members.get(p) == Some(w))
            .map(|(&p, _)| p)
            .collect();
        for player in players {
            for &shown in &told {
                self.send_unrecorded(player, PlayerCommand::Weather(shown));
            }
        }
    }

    /// Tells a player who entered a world what its weather is.
    fn show_newcomers(&mut self) {
        let due: Vec<(EntityId, String)> = self
            .members
            .iter()
            .filter(|(p, w)| self.weather.shown.get(p) != Some(w))
            .map(|(p, w)| (*p, w.clone()))
            .collect();
        for (player, world) in due {
            let levels = self.weather_levels(&world);
            // The client built the level anew with a clear sky, so only rain is
            // worth telling, as vanilla does.
            self.weather.shown.insert(player, world);
            if levels.is_raining() {
                for shown in [
                    WeatherShown::Raining(true),
                    WeatherShown::Rain(levels.rain()),
                    WeatherShown::Thunder(levels.thunder()),
                ] {
                    // Left out of replay records, as the time is: it starts from a file.
                    self.send_unrecorded(player, PlayerCommand::Weather(shown));
                }
            }
        }
    }

    /// Writes the weather of each save, and returns what was not written.
    pub(crate) fn save_weather(&mut self) -> Vec<String> {
        let mut written = BTreeSet::new();
        let mut failed = Vec::new();
        for (world, slot) in &self.commands.weather {
            if let Some(weather) = self.weather.saved.get(&slot.id)
                && written.insert(&slot.id)
                && let Err(e) = slot.saved.write(weather)
            {
                tracing::warn!(
                    minecraft.world.id = %world,
                    exception.message = %e,
                    "the weather was not saved"
                );
                failed.push(format!("the weather of {world}"));
            }
        }
        self.save_failed(failed.len() as u64);
        failed
    }
}
