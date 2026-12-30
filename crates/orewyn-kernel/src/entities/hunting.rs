//! Monsters that see a player and go for them, as vanilla does. Who they go for is kept as the
//! anger of [`super::anger`]; a target that stays unseen is forgotten.
//!
//! `ponytail:` players only; villagers and golems take no damage yet.

use super::anger::MEMORY;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// The ticks between two looks around, spread over the mobs.
const EVERY: u64 = 10;

impl State {
    /// Lets each monster that looks in this tick keep or find its target.
    pub(crate) fn tick_hunting(&mut self) {
        self.drop_lost_doors();
        let near = self.footprint_entities().into_iter();
        let looking: Vec<EntityId> = near
            .filter(|id| (self.tick + id.0).is_multiple_of(EVERY))
            .filter_map(|id| Some((id, self.entities.all.get(&id)?)))
            .filter(|(_, e)| e.owner.is_none() && !e.steered && !e.wounds.is_dying())
            .filter(|(_, e)| self.simulates(e))
            .map(|(id, _)| id)
            .collect();
        for id in looking {
            self.look_for_prey(id);
        }
    }

    fn look_for_prey(&mut self, id: EntityId) {
        let chooses = |e: &crate::kernel::entities::Entity| self.chooses_targets(e.world());
        if self.entities.all.get(&id).is_some_and(chooses) {
            return;
        }
        let Some(monster) = self.monster_of(id) else {
            return;
        };
        let range = monster.follow_range;
        let current = self.entities.all.get(&id).and_then(|e| e.anger);
        if let Some(anger) = current {
            if self.mob_sees(id, anger.at, range)
                && let Some(anger) = self
                    .entities
                    .all
                    .get_mut(&id)
                    .and_then(|e| e.anger.as_mut())
            {
                anger.left = anger.left.max(MEMORY);
            }
            return;
        }
        let Some(world) = self.entities.all.get(&id).map(|e| e.world().clone()) else {
            return;
        };
        let from = self.entities.all.get(&id).map_or([0.0; 3], |e| e.position);
        let mut players: Vec<(f64, EntityId)> = self
            .players
            .values()
            .filter(|&&p| self.members.get(&p) == Some(&world))
            .filter_map(|&p| {
                let at = self.activity.positions.get(&p)?.block();
                let far: f64 = (0..3).map(|i| (at[i] - from[i]).powi(2)).sum();
                (far <= range * range).then_some((far, p))
            })
            .collect();
        players.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        for (_, player) in players {
            if self.may_go_for(id, player) && self.mob_sees(id, player, range) {
                self.anger_for(id, player, MEMORY);
                return;
            }
        }
    }
}
