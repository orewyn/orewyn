//! What follows a blow that counted: only then does its target burn, get its effects or
//! draw lightning.

use crate::kernel::tick::State;

use super::blow::Blow;

impl State {
    pub(crate) fn on_hit(&mut self, blow: &Blow) {
        let then = &blow.on_hit;
        self.ignite(blow.target, then.ignite);
        self.affect_all(blow.target, blow.attacker, then.from, then.effects.clone());
        if then.channels {
            let member = self.members.get(&blow.target).cloned();
            let world = member.or_else(|| {
                let entity = self.entities.all.get(&blow.target)?;
                Some(entity.world().clone())
            });
            if let Some(world) = world {
                self.channel_entity(&world, blow.target, blow.attacker);
            }
        }
    }
}
