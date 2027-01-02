//! What a death starts over in the statistics, and who is told of it.

use crate::model::statistics::StatType;
use crate::model::{Deed, DeedEntity};

use crate::kernel::combat::Source;
use crate::kernel::statistics::facts::{Fact, Killer};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

use super::Slayer;

impl State {
    pub(super) fn note_death(
        &mut self,
        player: EntityId,
        killer: Option<&Slayer>,
        victim: Option<Box<DeedEntity>>,
        last: Source,
    ) {
        // As vanilla: phantoms start over.
        if let Some(statistics) = self.statistics.get(&player) {
            let mut statistics = statistics.lock();
            statistics.reset(StatType::Custom, "minecraft:time_since_rest");
            statistics.reset(StatType::Custom, "minecraft:time_since_death");
        }
        // A mob counts by its type.
        let mob = killer.and_then(|k| k.mob);
        let slayer = killer
            .map(|k| k.id)
            .filter(|k| self.members.contains_key(k));
        let kind = mob.map(|mob| format!("minecraft:{mob}"));
        let told = match (&kind, slayer) {
            (Some(kind), _) => Killer::Mob(kind),
            (None, Some(slayer)) => Killer::Player(slayer),
            (None, None) => Killer::None,
        };
        self.tell_fact(player, Fact::Died(told));
        // As vanilla: killing oneself is no kill.
        if let Some(killer) = slayer.filter(|&k| kind.is_none() && k != player) {
            let blow = self.deed_blow(last, Some(killer));
            if let Some(victim) = victim {
                self.kill_deeds(killer, victim, last);
            }
            self.deed(player, || Deed::KilledByPlayer(blow));
        }
    }
}
