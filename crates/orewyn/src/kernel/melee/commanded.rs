//! A hit that a plugin asked for, with the point or the entity that it comes from
//! ([ADR-0658](../../../../../docs/adr/ADR-0658-plugins-name-where-damage-comes-from.md)).

use crate::kernel::combat::{Cause, Source};
use crate::kernel::entities::Origin;
use crate::kernel::projectiles::Thrown;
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
        let (position, attacker, direct) = match origin {
            Origin::At(position) => (position, None, None),
            Origin::By { by, cause } => {
                let by = self.any_by_uuid(by);
                let at = by.and_then(|id| self.knocks_from(id, target));
                let Some((position, cause)) = at.zip(self.any_by_uuid(cause)) else {
                    return;
                };
                let direct = by.filter(|id| *id != cause).and_then(|id| {
                    let entity = self.entities.all.get(&id)?;
                    Some(entity.kind.info()?.name)
                });
                (position, Some(cause), direct)
            }
        };
        let cause = match attacker {
            Some(a) if self.members.contains_key(&a) => Cause::Player,
            Some(a) if self.is_living(a) => Cause::Mob,
            _ => Cause::Environment,
        };
        let source = Source {
            cause,
            position: Some(position),
            direct,
            ..Source::environment(kind)
        };
        let mut blow = Blow::new(target, source, amount);
        blow.attacker = attacker;
        blow.commanded = true;
        self.strike(blow);
    }

    /// The point that the knockback of a hit by `by` pushes `target` away from: where `by`
    /// is, and for a shot thing that flies, behind `target` against its flight, as vanilla.
    fn knocks_from(&self, by: EntityId, target: EntityId) -> Option<[f64; 3]> {
        let shot = self.entities.all.get(&by).filter(|e| {
            let kind = e.kind.info().map(|k| k.name);
            kind.and_then(Thrown::of_entity).is_some()
        });
        if let Some([x, _, z]) = shot
            .map(|e| e.velocity)
            .filter(|v| v[0] != 0.0 || v[2] != 0.0)
        {
            let (_, at, _) = self.place_of(target)?;
            return Some([at[0] - x, at[1], at[2] - z]);
        }
        self.place_of(by).map(|(_, at, _)| at)
    }
}
