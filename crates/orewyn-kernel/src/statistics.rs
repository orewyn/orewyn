//! The statistics of the players: what plugins count, kept, saved and shown, and what players
//! did, told to the plugins that count it
//! ([ADR-0286](../../../docs/adr/ADR-0286-statistics-travel-with-the-player-data.md)).

use uuid::Uuid;

use crate::kernel::Shared;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::statistics::{StatType, Statistics};
use crate::model::{PlayerCommand, SavedPlayer};

mod damage;
pub(crate) mod facts;
mod mining;
pub(crate) mod movement;
mod screens;

impl State {
    /// Adds to a counter and tells the plugins.
    pub(crate) fn add_statistic(
        &mut self,
        player: EntityId,
        kind: StatType,
        number: i32,
        amount: i32,
    ) {
        let Some(statistics) = self.statistics.get(&player) else {
            return;
        };
        let counted = {
            let mut statistics = statistics.lock();
            let value = statistics.add_number(kind, number, amount);
            value.zip(statistics.name_of(kind, number).cloned())
        };
        if let Some((value, key)) = counted {
            self.tell_statistic(player, kind, key, value, amount);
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
        if let Some(ids) = &self.player_settings.statistic_keys {
            statistics.use_ids(ids);
        }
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
}
