//! What an arrow or a trident does where it ends: it hurts, or it sticks and can be picked
//! up.

use orewyn_shared::world::ticks::TickRandom;

use super::launch::{narrow, unit};
use super::{Enchanted, Shot, Thrown};
use crate::kernel::combat::ArrowShot;
use crate::kernel::melee::{OnHit, Projectile};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::vehicle::Harm;
use crate::model::SoundCategory;

/// Ticks that a stuck arrow shakes.
const SHAKES: u8 = 7;
/// An arrow does its speed times this as damage.
const BASE_DAMAGE: f64 = 2.0;
/// The seconds that a burning arrow sets its victim alight for.
const FLAME_SECONDS: f32 = 5.0;
/// Keeps the random source of arrows apart from those of the ticks.
const SALT: u64 = 0xA110;

impl State {
    fn arrow_random(&self, id: EntityId) -> TickRandom {
        TickRandom::new(&[self.tick, SALT, id.0])
    }

    fn hit_sound(&mut self, world: &str, at: [f64; 3], name: &str, pitch: f32) {
        self.sound_near(world, at, name, SoundCategory::Neutral, (1.0, pitch));
    }

    /// The arrow reached a block in this tick.
    pub(super) fn arrow_stuck(&mut self, world: &str, shot: &mut Shot) {
        let mut random = TickRandom::new(&[self.tick, SALT, shot.flight.ticks.into()]);
        let name = if shot.kind == Thrown::Trident {
            "item.trident.hit_ground"
        } else {
            hit_name(shot)
        };
        self.hit_sound(world, shot.flight.position, name, pitch(&mut random));
        if let Some(arrow) = &mut shot.arrow {
            arrow.shakes = SHAKES;
            arrow.critical = false;
            arrow.stuck_for = 0;
        }
    }

    /// The arrow met a player or a mob.
    pub(super) fn arrow_hit(&mut self, id: EntityId, mut shot: Box<Shot>, target: EntityId) {
        let Some(world) = self.entities.all.get(&id).map(|e| e.world().clone()) else {
            return;
        };
        if shot.kind == Thrown::Trident {
            return self.trident_hit(id, &world, shot, target);
        }
        let at = shot.flight.position;
        let mut random = self.arrow_random(id);
        self.hit_sound(&world, at, hit_name(&shot), pitch(&mut random));
        let Some(mut enchanted) = shot.arrow.as_ref().map(|a| a.enchanted.clone()) else {
            return;
        };
        let speed = shot
            .flight
            .velocity
            .iter()
            .map(|v| v * v)
            .sum::<f64>()
            .sqrt();
        let mut amount = narrow((speed * (BASE_DAMAGE + f64::from(enchanted.damage))).ceil());
        if shot.arrow.as_ref().is_some_and(|a| a.critical) {
            amount += narrow((unit(&mut random) * f64::from(amount / 2.0 + 2.0).floor()).floor());
        }
        let cart = self.tracking.cart_number(&world, target.0);
        if let Some(number) = cart.filter(|&n| enchanted.burning && self.is_tnt_cart(&world, n)) {
            let velocity = shot.flight.velocity;
            self.burning_arrow_hits_cart(&world, number, velocity, amount, shot.owner);
            return self.remove_entity(id);
        }
        let pierces = enchanted.piercing > 0;
        if pierces {
            // One more than its level, and it is gone.
            if enchanted.passed.len() > usize::from(enchanted.piercing) {
                return self.remove_entity(id);
            }
            enchanted.passed.push(target);
            if let Some(arrow) = &mut shot.arrow {
                arrow.enchanted.passed.clone_from(&enchanted.passed);
            }
        }
        if self.harm_vehicle(&world, target, Harm::hit(amount, shot.owner)) {
            return self.end_or_pierce(id, shot, pierces);
        }
        if self.hit_crystal(&world, target, shot.owner)
            || self.hit_hanging(&world, target, shot.owner, true)
        {
            return self.end_or_pierce(id, shot, pierces);
        }
        // ponytail: a mob that has no health only takes the arrow.
        let player = self.members.contains_key(&target);
        if !player && self.mob_at(target).is_none() {
            return self.end_or_pierce(id, shot, pierces);
        }
        let hit = Projectile {
            attacker: shot.owner,
            direct: Some(shot.kind.entity()),
            velocity: shot.flight.velocity,
            kind: "arrow",
            amount,
            knocks_back: false,
            shove: shove(shot.flight.velocity, enchanted.knockback),
        };
        let on_hit = self.arrow_on_hit(id, &shot, &enchanted);
        if self.projectile_hit_then(target, &hit, on_hit) {
            if let Some(owner) = shot.owner.filter(|&o| player && o != target) {
                self.sound_to(owner, "entity.arrow.hit_player");
            }
            return self.end_or_pierce(id, shot, pierces);
        }
        // Who cannot be hurt now sends it back.
        shot.flight.velocity = shot.flight.velocity.map(|v| v * -0.2);
        shot.left_owner = true;
        self.keep_shot(id, shot);
        if let Some(e) = self.entities.all.get_mut(&id) {
            e.needs_sync = true;
        }
    }
}

impl State {
    /// What the arrow `id` does to what it hits, besides its damage.
    fn arrow_on_hit(&self, id: EntityId, shot: &Shot, enchanted: &Enchanted) -> OnHit {
        OnHit {
            head: shot.wait.head,
            effects: self.arrow_effects(id, shot),
            from: shot.flight.position,
            ignite: if enchanted.burning {
                FLAME_SECONDS
            } else {
                0.0
            },
            channels: false,
            arrow: Some(ArrowShot {
                entity: id.0,
                crossbow: shot.arrow.as_ref().is_some_and(|a| a.crossbow),
                pierces: enchanted.piercing > 0,
            }),
            ..OnHit::default()
        }
    }

    /// An arrow that hit an entity is gone, unless it pierces and flies on.
    fn end_or_pierce(&mut self, id: EntityId, shot: Box<Shot>, pierces: bool) {
        if pierces {
            self.keep_shot(id, shot);
        } else {
            self.remove_entity(id);
        }
    }
}

/// The push that Punch adds, level along the way of the arrow.
fn shove([x, _, z]: [f64; 3], knockback: f32) -> Option<[f64; 2]> {
    let length = x.hypot(z);
    let power = f64::from(knockback) * 0.6;
    (power > 0.0 && length > 0.0).then(|| [x / length * power, z / length * power])
}

/// What an arrow sounds like when it hits.
fn hit_name(shot: &Shot) -> &'static str {
    if shot.arrow.as_ref().is_some_and(|a| a.crossbow) {
        "item.crossbow.hit"
    } else {
        "entity.arrow.hit"
    }
}

/// Vanilla's pitch of what hits a block or a body.
fn pitch(random: &mut TickRandom) -> f32 {
    1.2 / (narrow(unit(random)) * 0.2 + 0.9)
}
