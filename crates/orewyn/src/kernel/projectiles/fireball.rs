//! A small fireball that meets something, as vanilla's `SmallFireball`: it hurts and sets
//! alight, or it lights what it hit.

use orewyn_shared::world::behaviour::{Dispensed, Pos, Side};
use orewyn_shared::world::game_rules::MOB_GRIEFING;

use super::{Hit, Shot, Struck};
use crate::kernel::melee::{OnHit, Projectile};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::vehicle::Harm;

const DAMAGE: f32 = 5.0;
/// The seconds that whom it hits burns.
const BURNS: f32 = 5.0;

/// The face of the block that a flight with `velocity` met at `struck`.
fn face(struck: Struck, velocity: [f64; 3]) -> Option<Side> {
    let before = struck.before(velocity);
    let sides = [
        Side::Down,
        Side::Up,
        Side::North,
        Side::South,
        Side::West,
        Side::East,
    ];
    sides.into_iter().find(|s| s.from(struck.block) == before)
}

impl State {
    /// Ends the fireball where it met `target`, or the block of `hit`.
    pub(super) fn fireball_hit(
        &mut self,
        id: EntityId,
        shot: &Shot,
        hit: Hit,
        target: Option<EntityId>,
    ) {
        let Some(world) = self.entities.all.get(&id).map(|e| e.world().clone()) else {
            return;
        };
        if let Some(target) = target {
            let blow = Projectile {
                attacker: shot.owner,
                direct: Some(shot.kind.entity()),
                velocity: shot.flight.velocity,
                kind: if shot.owner.is_some() {
                    "fireball"
                } else {
                    "unattributed_fireball"
                },
                amount: DAMAGE,
                knocks_back: true,
                shove: None,
            };
            let on_hit = OnHit {
                ignite: BURNS,
                ..OnHit::default()
            };
            self.projectile_hit_then(target, &blow, on_hit);
        }
        if let Some(target) = target {
            // It burns, so it sets off a TNT cart.
            let harm = Harm {
                ignites: true,
                ..Harm::hit(DAMAGE, shot.owner)
            };
            self.harm_vehicle(&world, target, harm);
        }
        if let Some(target) = target {
            self.hit_crystal(&world, target, shot.owner);
        }
        if let Hit::Block(struck) = hit
            && let Some(face) = face(struck, shot.flight.velocity)
            && self.may_light(&world, shot.owner)
        {
            self.fireball_lights(&world, struck.block, face);
        }
        self.remove_entity(id);
    }

    /// A mob's fireball sets nothing alight while `mob_griefing` is off.
    fn may_light(&mut self, world: &str, owner: Option<EntityId>) -> bool {
        owner.is_none_or(|o| self.members.contains_key(&o))
            || self.rules_of(world).bool(MOB_GRIEFING)
    }

    /// Lights what it hit and the air at the face it met. The block providers take a
    /// dispensed fire charge to be this.
    fn fireball_lights(&mut self, world: &str, block: Pos, face: Side) {
        let burnt = Dispensed {
            components: &[],
            item: "minecraft:fire_charge",
            from: block,
            facing: face,
        };
        self.use_on_blocks(world, &burnt);
    }
}
