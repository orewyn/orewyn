//! A small fireball that meets something, as vanilla's `SmallFireball`: it hurts and sets
//! alight, or it lights what it hit.

use orewyn_shared::world::behaviour::{Dispensed, Pos, Side};

use super::{Hit, Shot, Struck};
use crate::kernel::melee::Projectile;
use crate::kernel::minecart::Harm;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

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
        let Some(world) = self.entities.all.get(&id).map(|e| e.world.clone()) else {
            return;
        };
        // ponytail: a mob only takes the fireball, until mobs have health (issue 207).
        if let Some(target) = target.filter(|t| self.members.contains_key(t)) {
            let blow = Projectile {
                attacker: shot.owner,
                velocity: shot.flight.velocity,
                kind: "unattributed_fireball",
                amount: DAMAGE,
                knocks_back: true,
                shove: None,
            };
            if self.projectile_hit(target, &blow) {
                self.ignite(target, BURNS);
            }
        }
        if let Some(number) = target.and_then(|t| self.tracking.cart_number(&world, t.0)) {
            // It burns, so it sets off a TNT cart.
            let harm = Harm {
                ignites: true,
                ..Harm::hit(DAMAGE, shot.owner)
            };
            self.damage_cart(&world, number, harm);
        }
        if let Hit::Block(struck) = hit
            && let Some(face) = face(struck, shot.flight.velocity)
        {
            self.fireball_lights(&world, struck.block, face);
        }
        self.remove_entity(id);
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
