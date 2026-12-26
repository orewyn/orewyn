//! Where a player last died, which its client hears for the recovery compass.

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{BlockPlace, CombatCommand, PlayerCommand};

impl super::Deaths {
    pub(crate) fn last(&self, player: EntityId) -> Option<&BlockPlace> {
        self.last.get(&player)
    }
}

impl State {
    /// Keeps where a player died.
    pub(super) fn mark_death(&mut self, player: EntityId, world: &str) {
        let Some(at) = self.activity.positions.get(&player) else {
            return;
        };
        #[expect(clippy::cast_possible_truncation, reason = "a block position")]
        let pos = at.block().map(|v| v.floor() as i32);
        let place = BlockPlace {
            dimension: world.to_owned(),
            pos,
        };
        self.deaths.last.insert(player, place);
        self.tell_last_death(player);
    }

    /// Restores it as a player joins. The client of a joining player waits for this
    /// before its join packet, so it is the first command that it gets.
    pub(crate) fn join_last_death(&mut self, player: EntityId, saved: Option<&BlockPlace>) {
        if let Some(place) = saved {
            self.deaths.last.insert(player, place.clone());
        }
        self.tell_last_death(player);
    }

    fn tell_last_death(&mut self, player: EntityId) {
        let place = self.deaths.last(player).cloned();
        let told = CombatCommand::LastDeath(place);
        self.send_command(player, PlayerCommand::Combat(told));
    }
}
