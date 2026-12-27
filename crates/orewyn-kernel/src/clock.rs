//! The day cycle: each clock runs one tick for each tick, players hear of
//! their world's every second and when they enter it, and saved worlds keep
//! it ([ADR-0221](../../../docs/adr/ADR-0221-world-time-in-vanillas-files.md)).

use std::collections::{BTreeMap, BTreeSet};

use crate::model::PlayerCommand;
use crate::model::time::{TimeShown, WorldTime};
use orewyn_contracts::Part;
use orewyn_shared::world::DimensionType;
use orewyn_shared::world::behaviour::BlockView as _;
use orewyn_shared::world::game_rules::ADVANCE_TIME;

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// How often players hear the time, as in vanilla.
const SHOW_EVERY: u64 = 20;
/// How often the time is saved, vanilla's autosave interval.
const SAVE_EVERY: u64 = 6000;

/// The clocks of the worlds.
#[derive(Debug, Default)]
pub(crate) struct Clocks {
    /// By the ID of the clock: a world's own, or the one it shares.
    times: BTreeMap<String, WorldTime>,
    /// The world whose time each player was last told.
    shown: BTreeMap<EntityId, String>,
}

impl Clocks {
    /// Tells every player the time again in the next tick.
    pub(crate) fn show_again(&mut self) {
        self.shown.clear();
    }

    /// Drops the clock of a world with its own, temporary one.
    pub(crate) fn forget(&mut self, world: &str) {
        self.times.remove(world);
    }
}

impl State {
    /// Advances every clock once and tells the players who need it.
    pub(crate) fn tick_clocks(&mut self) {
        let mut ticked = BTreeSet::new();
        let moves = !self.ticking.stands();
        for world in self.worlds.list() {
            let id = self.clock_id(&world);
            let advance = self.day_advances(&world);
            let time = self.time_of(&world);
            if ticked.insert(id) && moves {
                if advance {
                    time.tick();
                } else {
                    time.game += 1;
                }
            }
            let time = *time;
            let chunks = self.chunks.get(&world);
            let dimension = chunks.map_or(DimensionType::OVERWORLD, |c| c.dimension_type());
            self.worlds.publish_clock(&world, &time, dimension);
            self.publish_settings(&world);
        }
        let again = self.tick.is_multiple_of(SHOW_EVERY);
        let due: Vec<(EntityId, String)> = self
            .members
            .iter()
            .filter(|(p, w)| again || self.clocks.shown.get(p) != Some(w))
            .map(|(p, w)| (*p, w.clone()))
            .collect();
        for (player, world) in due {
            let advance = self.day_advances(&world);
            let time = *self.time_of(&world);
            let command = PlayerCommand::Time(TimeShown::World {
                game: time.game,
                day: time.day,
                rate: if advance { time.shown_rate() } else { 0.0 },
            });
            self.send_unrecorded(player, command);
            self.clocks.shown.insert(player, world);
        }
        if self.autosaves() && self.tick.is_multiple_of(SAVE_EVERY) {
            self.save_clocks();
        }
    }

    /// Whether the day of a world passes: its rule, unless `vanilla:daylight` is off.
    fn day_advances(&mut self, world: &str) -> bool {
        self.cfg.parts.on(Part::Daylight) && self.rules_of(world).bool(ADVANCE_TIME)
    }

    fn clock_id(&self, world: &str) -> String {
        let slot = self.commands.clocks.get(world);
        slot.map_or_else(|| world.to_owned(), |s| s.id.clone())
    }

    /// The clock of a world, read from its save the first time.
    pub(crate) fn time_of(&mut self, world: &str) -> &mut WorldTime {
        let id = self.clock_id(world);
        let slot = self.commands.clocks.get(world);
        self.clocks.times.entry(id).or_insert_with(|| {
            slot.map(|s| s.saved.read())
                .transpose()
                .unwrap_or_else(|e| {
                    tracing::warn!(
                        minecraft.world.id = %world,
                        exception.message = %e,
                        "the time was not read"
                    );
                    None
                })
                .flatten()
                .unwrap_or_default()
        })
    }

    /// Sets the time of day of a world; every player hears it at once.
    pub(crate) fn set_day_time(&mut self, world: &str, day: u64) {
        let time = self.time_of(world);
        let changed = time.day != day;
        (time.day, time.partial) = (day, 0.0);
        self.clocks.show_again();
        if changed {
            self.settings_changed(world, "time");
        }
    }

    /// Changes how the clock of a world runs; every player hears it at once.
    pub(crate) fn change_clock(&mut self, world: &str, change: impl FnOnce(&mut WorldTime)) {
        let time = self.time_of(world);
        let before = *time;
        change(time);
        if *time != before {
            self.clocks.show_again();
            self.settings_changed(world, "time");
        }
    }

    /// Writes each clock that has a save, and returns what was not written.
    pub(crate) fn save_clocks(&mut self) -> Vec<String> {
        let mut written = BTreeSet::new();
        let mut failed = Vec::new();
        for (world, slot) in &self.commands.clocks {
            if let Some(time) = self.clocks.times.get(&slot.id)
                && written.insert(&slot.id)
                && let Err(e) = slot.saved.write(*time)
            {
                tracing::warn!(
                    minecraft.world.id = %world,
                    exception.message = %e,
                    "the time was not saved"
                );
                failed.push(format!("the time of world {world}"));
            }
        }
        self.save_failed(failed.len() as u64);
        failed
    }

    /// Like [`Self::send_command`], and left out of replay records: the time
    /// starts from a file, which a replay does not have.
    pub(crate) fn send_unrecorded(&mut self, entity: EntityId, command: PlayerCommand) -> bool {
        if !self.clients.contains_key(&entity) {
            return false;
        }
        let refused = if self.play.behind.contains_key(&entity) {
            Some(command)
        } else {
            self.offer(entity, command)
        };
        refused.is_none_or(|command| self.hold_back(entity, command))
    }

    /// Queues a command for a client if it fits, and gives it back if not.
    pub(crate) fn offer(&self, entity: EntityId, command: PlayerCommand) -> Option<PlayerCommand> {
        let refused = self.clients.get(&entity)?.try_send(command).err()?;
        tracing::warn!("a player's command queue is full");
        Some(refused.into_inner())
    }
}
