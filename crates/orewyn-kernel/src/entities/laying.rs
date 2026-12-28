//! What a mob drops when its mind says that it lays: the roll of the table of its rule.

use orewyn_shared::world::game_rules::MOB_DROPS;

use crate::kernel::item_flow::Cause;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::SoundCategory;

impl State {
    /// Drops what `id` lays, with the sound of laying.
    pub(super) fn lay(&mut self, id: EntityId) {
        let Some(e) = self.entities.all.get(&id) else {
            return;
        };
        let (world, at) = (e.world().clone(), e.position);
        let Some(name) = e.kind.info().map(|k| k.name) else {
            return;
        };
        let Some(rules) = self.mob_rules(&world, name).laying else {
            return;
        };
        if !self.rules_of(&world).bool(MOB_DROPS) {
            return;
        }
        let drops = self.roll_for(id, &rules.table);
        if drops.is_empty() {
            return;
        }
        for stack in drops {
            self.made_flow(&stack, Cause::Loot);
            self.drop_from_entity(&world, at, stack);
        }
        if !rules.sound.is_empty() {
            let neutral = SoundCategory::Neutral;
            self.sound_near(&world, at, &rules.sound, neutral, (1.0, 1.0));
        }
    }
}
