//! A mob that makes another of its type without a second parent, as its mind chose
//! ([ADR-0798](../../../../docs/adr/ADR-0798-the-mind-of-a-mob-runs-allays.md)).

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// The entity event that shows hearts.
const HEARTS: i8 = 18;

impl State {
    /// Makes a new mob of the type of `id` where it stands, and has both rest as the
    /// breeding rule of the type says. A type without that rule, a baby and a resting mob
    /// make none.
    pub(super) fn duplicate(&mut self, id: EntityId) {
        let Some(e) = self.entities.all.get(&id) else {
            return;
        };
        let (Some(kind), 0) = (e.kind.info().map(|k| k.name), e.life.age) else {
            return;
        };
        let (world, position, yaw) = (e.world().clone(), e.position, e.rotation[0]);
        let Some(rule) = self.mob_rules(&world, kind).breeding else {
            return;
        };
        let Some(copy) = self.egg_mob(&world, kind, position, yaw) else {
            return;
        };
        // Like one that was summoned, not one of the spawn cycle.
        if let Some(e) = self.entities.all.get_mut(&copy) {
            e.natural = None;
        }
        for mob in [id, copy] {
            if let Some(e) = self.entities.all.get_mut(&mob) {
                e.life.bred(rule.rest);
                self.tracking.status(world.clone(), mob, HEARTS);
            }
        }
    }
}
