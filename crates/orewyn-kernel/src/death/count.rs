//! What a death counts in the statistics.

use crate::model::Deed;
use crate::model::statistics::StatType;

use crate::kernel::combat::Source;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

impl State {
    pub(super) fn count_death(&mut self, player: EntityId, killer: Option<EntityId>, last: Source) {
        self.count(player, StatType::Custom, "minecraft:deaths", 1);
        // As vanilla: phantoms start over.
        if let Some(statistics) = self.statistics.get(&player) {
            let mut statistics = statistics.lock();
            statistics.reset(StatType::Custom, "minecraft:time_since_rest");
            statistics.reset(StatType::Custom, "minecraft:time_since_death");
        }
        // A mob counts by its type; an entity that is not living counts as nobody.
        let mob = killer.filter(|&k| self.is_living(k));
        let mob = mob.and_then(|k| self.entities.all.get(&k)?.kind.info());
        if let Some(mob) = mob {
            let kind = format!("minecraft:{}", mob.name);
            self.count(player, StatType::KilledBy, &kind, 1);
        } else if let Some(killer) = killer.filter(|k| self.members.contains_key(k)) {
            self.count(player, StatType::KilledBy, "minecraft:player", 1);
            self.count(killer, StatType::Killed, "minecraft:player", 1);
            self.count(killer, StatType::Custom, "minecraft:player_kills", 1);
            // As vanilla: killing oneself is no kill.
            if killer != player {
                let blow = self.deed_blow(last, Some(killer));
                self.kill_deeds(killer, "minecraft:player", last);
                self.deed(player, || Deed::KilledByPlayer(blow));
            }
        }
    }
}
