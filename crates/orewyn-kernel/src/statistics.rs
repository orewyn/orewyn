//! What players do, counted as vanilla counts it
//! ([ADR-0286](../../../docs/adr/ADR-0286-statistics-travel-with-the-player-data.md)).

use uuid::Uuid;

use crate::kernel::Shared;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::ItemStack;
use crate::model::statistics::{StatType, Statistics};
use crate::model::{PlayerCommand, SavedPlayer};
use orewyn_contracts::Part;

mod damage;
mod mining;
pub(crate) mod movement;
mod screens;

impl State {
    /// Counts what a player did, unless `vanilla:statistics` is off.
    pub(crate) fn count(&mut self, player: EntityId, kind: StatType, key: &str, amount: i32) {
        if self.cfg.parts.on(Part::Statistics) {
            self.add_statistic(player, kind, key, amount);
        }
    }

    /// Adds to a counter and tells the plugins, for a change that a plugin makes too.
    pub(crate) fn add_statistic(
        &mut self,
        player: EntityId,
        kind: StatType,
        key: &str,
        amount: i32,
    ) {
        let Some(statistics) = self.statistics.get(&player) else {
            return;
        };
        let value = {
            let mut statistics = statistics.lock();
            statistics.add(kind, key, amount);
            statistics.get(kind, key)
        };
        self.tell_statistic(player, kind, key, value, amount);
    }

    /// Adds to one of vanilla's named counters.
    pub(crate) fn custom(&mut self, player: EntityId, key: &str, amount: i32) {
        self.count(player, StatType::Custom, key, amount);
    }

    /// The items of `stack` that the player threw away.
    pub(crate) fn count_drop(&mut self, player: EntityId, stack: &ItemStack) {
        let count = i32::from(stack.count);
        self.count(player, StatType::Dropped, &stack.kind.name, count);
        self.custom(player, "minecraft:drop", 1);
    }

    /// What a click took out of a crafting or other output slot.
    pub(crate) fn count_crafted(&mut self, player: EntityId, made: Option<&ItemStack>, count: u32) {
        if let Some(made) = made.filter(|_| count > 0) {
            let count = i32::try_from(count).unwrap_or(i32::MAX);
            self.count(player, StatType::Crafted, &made.kind.name, count);
        }
    }

    /// Takes over what the store had, all of it new to the client that joined.
    pub(crate) fn join_statistics(
        &mut self,
        player: EntityId,
        uuid: Uuid,
        saved: Option<&SavedPlayer>,
    ) {
        // ponytail: a replay has no store, so it shows none for a player without
        // player data. Upgrade path: record them in `Input::Joined`.
        let store = self.player_settings.store.as_ref();
        let mut statistics = saved.map_or_else(
            || store.map_or_else(Statistics::default, |s| s.statistics(uuid)),
            |s| s.statistics.clone(),
        );
        statistics.mark_all_changed();
        let statistics = Shared::new(statistics);
        self.worlds
            .set_client(player, |row| row.statistics = statistics.clone());
        self.statistics.insert(player, statistics);
    }

    /// The statistics screen asks: what changed since it last asked.
    pub(crate) fn send_statistics(&mut self, player: EntityId) {
        if let Some(statistics) = self.statistics.get(&player) {
            let changed = statistics.lock().take_changes();
            self.send_command(player, PlayerCommand::Statistics(changed));
        }
    }

    pub(crate) fn count_leave(&mut self, uuid: Uuid) {
        if let Some(&player) = self.players.get(&uuid) {
            self.custom(player, "minecraft:leave_game", 1);
        }
    }

    /// The instance stops, which disconnects everyone.
    pub(crate) fn count_leaves(&mut self) {
        if !self.cfg.parts.on(Part::Statistics) {
            return;
        }
        for &player in self.players.values() {
            if let Some(statistics) = self.statistics.get(&player) {
                statistics
                    .lock()
                    .add(StatType::Custom, "minecraft:leave_game", 1);
            }
        }
    }

    /// One tick of each player who is online.
    pub(crate) fn count_time(&mut self) {
        if !self.cfg.parts.on(Part::Statistics) {
            return;
        }
        for (player, statistics) in &self.statistics {
            let mut statistics = statistics.lock();
            let mut tick = |key| statistics.add(StatType::Custom, key, 1);
            tick("minecraft:play_time");
            tick("minecraft:total_world_time");
            tick("minecraft:time_since_death");
            // As vanilla: not while in bed.
            if !self.rest.is_asleep(*player) {
                tick("minecraft:time_since_rest");
            }
            if self.bodies.get(player).is_some_and(|b| b.stance.sneaking) {
                tick("minecraft:sneak_time");
            }
        }
    }
}
