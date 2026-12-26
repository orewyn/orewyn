//! A hit that a plugin asked for, with the point or the entity that it comes from
//! ([ADR-0645](../../../../../docs/adr/ADR-0645-plugins-name-where-damage-comes-from.md)).

use crate::kernel::combat::{Cause, Source};
use crate::kernel::entities::Origin;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

use super::blow::Blow;

impl State {
    /// Does nothing when the damage type is unknown or an entity of `origin` is gone.
    pub(crate) fn strike_from(
        &mut self,
        target: EntityId,
        kind: &str,
        amount: f32,
        origin: Origin,
    ) {
        let data = self.player_settings.combat.as_ref();
        let Some(kind) = data.and_then(|d| d.kind(kind)) else {
            return;
        };
        let (position, attacker) = match origin {
            Origin::At(position) => (position, None),
            Origin::By { by, cause } => {
                let at = self.any_by_uuid(by).and_then(|id| self.place_of(id));
                let Some(((_, position, _), cause)) = at.zip(self.any_by_uuid(cause)) else {
                    return;
                };
                (position, Some(cause))
            }
        };
        let cause = match attacker {
            Some(a) if self.members.contains_key(&a) => Cause::Player,
            Some(a) if self.can_be_hurt(a) => Cause::Mob,
            _ => Cause::Environment,
        };
        let source = Source {
            cause,
            position: Some(position),
            ..Source::environment(kind)
        };
        let mut blow = Blow::new(target, source, amount);
        blow.attacker = attacker;
        blow.commanded = true;
        self.strike(blow);
    }
}
