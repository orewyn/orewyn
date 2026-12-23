//! The day cycle: each world's clocks run one tick for each tick, players
//! hear of them every second and when they enter a world, and worlds with a
//! folder keep them ([ADR 0207](../../../docs/adr/0207-world-time.md)).

use std::collections::BTreeMap;

use orewyn_model::PlayerCommand;
use orewyn_model::time::{WorldTime, read_time, write_time};

use crate::store::EntityId;
use crate::tick::State;

/// How often players hear the time, as in vanilla.
const SHOW_EVERY: u64 = 20;
/// How often the time is saved, vanilla's autosave interval.
const SAVE_EVERY: u64 = 6000;

/// The clocks of the worlds.
#[derive(Debug, Default)]
pub(crate) struct Clocks {
    times: BTreeMap<String, WorldTime>,
    /// The world whose time each player was last told.
    shown: BTreeMap<EntityId, String>,
}

impl State {
    /// Advances every world's clocks and tells the players who need it.
    pub(crate) fn tick_clocks(&mut self) {
        for world in self.worlds.list() {
            let time = self.time_of(&world);
            time.game += 1;
            time.day += 1;
            let day = time.day;
            self.worlds.set_day_time(&world, day);
        }
        let again = self.tick.is_multiple_of(SHOW_EVERY);
        let due: Vec<(EntityId, String)> = self
            .members
            .iter()
            .filter(|(p, w)| again || self.clocks.shown.get(p) != Some(w))
            .map(|(p, w)| (*p, w.clone()))
            .collect();
        for (player, world) in due {
            let WorldTime { game, day } = *self.time_of(&world);
            self.send_unrecorded(player, PlayerCommand::Time { game, day });
            self.clocks.shown.insert(player, world);
        }
        if self.tick.is_multiple_of(SAVE_EVERY) {
            self.save_clocks();
        }
    }

    /// The clocks of a world, read from its folder the first time.
    pub(crate) fn time_of(&mut self, world: &str) -> &mut WorldTime {
        let folder = self.commands.time_folders.get(world);
        self.clocks
            .times
            .entry(world.to_owned())
            .or_insert_with(|| {
                folder
                    .map(|f| read_time(f, world))
                    .transpose()
                    .unwrap_or_else(|e| {
                        tracing::warn!("the time of `{world}` was not read: {e}");
                        None
                    })
                    .unwrap_or_default()
            })
    }

    /// Sets the time of day of a world; every player hears it at once.
    pub(crate) fn set_day_time(&mut self, world: &str, day: u64) {
        self.time_of(world).day = day;
        self.clocks.shown.clear();
    }

    /// Writes the time of each world that has a folder.
    pub(crate) fn save_clocks(&self) {
        for (world, folder) in &self.commands.time_folders {
            if !self.commands.read_only_worlds.contains(world)
                && let Some(time) = self.clocks.times.get(world)
                && let Err(e) = write_time(folder, world, *time)
            {
                tracing::warn!("the time of `{world}` was not saved: {e}");
            }
        }
    }

    /// Like [`Self::send_command`], and left out of replay records: the time
    /// starts from a file, which a replay does not have.
    pub(crate) fn send_unrecorded(&mut self, entity: EntityId, command: PlayerCommand) -> bool {
        let Some(tx) = self.clients.get(&entity) else {
            return false;
        };
        let sent = tx.try_send(command).is_ok();
        if !sent {
            tracing::warn!("a player's command queue is full; a command was dropped");
        }
        sent
    }
}
