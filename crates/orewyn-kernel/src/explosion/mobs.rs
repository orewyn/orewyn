//! The blows of an explosion, and what it does to the mobs that have health.

use orewyn_shared::world::physics::{Aabb, Physics};

use super::Blast;
use super::entities::{EYES, impact};
use crate::kernel::combat::{Cause, DamageKind, Source};
use crate::kernel::entities::wounds::mob_size;
use crate::kernel::melee::Blow;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

pub(super) fn damage_type(blast: Blast) -> &'static str {
    if blast.respawn_point {
        "bad_respawn_point"
    } else if blast.owner.is_some() || blast.mob.is_some() {
        "player_explosion"
    } else {
        "explosion"
    }
}

/// The blow of an explosion on one of what it reaches.
pub(super) fn blow_of(blast: Blast, kind: DamageKind, target: EntityId, damage: f32) -> Blow {
    let cause = match (blast.owner, blast.mob) {
        (Some(_), _) => Cause::Player,
        (None, Some(_)) => Cause::Mob,
        (None, None) => Cause::Environment,
    };
    let source = Source {
        cause,
        position: Some(blast.center),
        direct: blast.entity,
        ..Source::environment(kind)
    };
    let mut blow = Blow::new(target, source, damage);
    blow.attacker = blast.owner.or(blast.mob);
    blow
}

impl State {
    /// Takes down the shulker bullets that the explosion reaches.
    pub(super) fn break_bullets(&mut self, world: &str, blast: Blast) {
        let far = f64::from(blast.radius) * 2.0;
        let near = self.entities.all.near(world, &blast.reach());
        for id in near {
            let reached = self.entities.all.get(&id).is_some_and(|e| {
                let [x, y, z] = [0, 1, 2].map(|a| e.position[a] - blast.center[a]);
                (x * x + y * y + z * z).sqrt() <= far
            });
            if reached {
                self.take_down(id);
            }
        }
    }

    /// Hurts the mobs that the explosion reaches; [`State::hurt_by`] has pushed them.
    pub(super) fn hurt_mobs(&mut self, world: &str, blast: Blast, physics: &dyn Physics) {
        let data = self.player_settings.combat.clone();
        let kind = data.and_then(|d| d.kind(damage_type(blast)));
        let near = self.entities.all.near(world, &blast.reach());
        let (Some(kind), Some(chunks)) = (kind, self.chunks.get(world)) else {
            return;
        };
        // A mob whose shot explodes did not explode itself.
        let exploded = blast.mob.filter(|_| blast.entity.is_none());
        let blaster = exploded.and_then(|id| self.blaster(id));
        let blows: Vec<Blow> = near
            .into_iter()
            .filter(|&id| blast.entity.is_some() || blast.mob != Some(id))
            .filter_map(|id| {
                let e = self.entities.all.get(&id)?;
                let (width, height) = mob_size(e)?;
                let body = Aabb::of_entity(e.position.into(), width, height);
                let hit = impact(blast, chunks, physics, e.position, height * EYES, body)?;
                let mut blow = blow_of(blast, kind, id, hit.damage);
                blow.blaster.clone_from(&blaster);
                Some(blow)
            })
            .collect();
        for blow in blows {
            self.strike(blow);
        }
    }
}
