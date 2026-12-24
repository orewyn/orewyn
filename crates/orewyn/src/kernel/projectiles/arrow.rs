//! What an arrow or a trident does where it ends: it hurts, or it sticks and can be picked
//! up.

use std::sync::Arc;

use orewyn_shared::world::physics::Aabb;
use orewyn_shared::world::ticks::TickRandom;

use super::bow::FLAGS;
use super::launch::{narrow, unit};
use super::{Shot, Thrown, step::Blocks};
use crate::kernel::drops::Collected;
use crate::kernel::melee::Projectile;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::statistics::StatType;
use crate::model::{GameMode, MetadataValue, SoundCategory};

/// The metadata index of whether an arrow sticks in a block.
const IN_GROUND: u8 = 10;
/// Ticks that an arrow sticks before it is gone, and that it shakes.
const LIFE: u32 = 1200;
const SHAKES: u8 = 7;
/// An arrow does its speed times this as damage.
const BASE_DAMAGE: f64 = 2.0;
/// How far the box of a player grows to pick something up: to the sides and up or down.
const REACH: [f64; 3] = [1.0, 0.5, 1.0];
/// Ticks in a block after which a trident has done its damage.
const SPENT_AFTER: u32 = 4;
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

    /// One tick of an arrow in a block: it falls when the block goes, a player picks it up,
    /// or its time ends.
    pub(super) fn step_stuck(&mut self, id: EntityId, world: &str, mut shot: Box<Shot>) {
        let Some(chunks) = self.chunks.get(world) else {
            return;
        };
        let Some(physics) = chunks.providers.physics.as_ref().map(Arc::clone) else {
            return;
        };
        let here = shot.flight.position;
        let around = Aabb {
            min: here.map(|v| v - 0.06),
            max: here.map(|v| v + 0.06),
        };
        let loose = physics.is_free(&Blocks(chunks), around);
        let Some(arrow) = &mut shot.arrow else {
            return;
        };
        arrow.shakes = arrow.shakes.saturating_sub(1);
        arrow.stuck_for += 1;
        arrow.spent |= arrow.stuck_for > SPENT_AFTER;
        if loose {
            arrow.stuck_for = 0;
            shot.flight.stuck = false;
        } else if arrow.stuck_for >= LIFE {
            return self.remove_entity(id);
        }
        let waits = arrow.shakes > 0 || loose;
        self.show_stuck(id, !loose);
        self.keep_shot(id, shot);
        if !waits {
            self.pick_up_arrow(id, world);
        }
    }

    /// Tells the clients whether an arrow sticks, when that changes.
    fn show_stuck(&mut self, id: EntityId, stuck: bool) {
        let value = MetadataValue::Bool(stuck);
        if let Some(e) = self.entities.all.get_mut(&id)
            && !e.metadata.contains(&(IN_GROUND, value.clone()))
        {
            e.describe(vec![(IN_GROUND, value), (FLAGS, MetadataValue::Byte(0))]);
        }
    }

    /// Gives a stuck arrow to the first player that touches it.
    pub(super) fn pick_up_arrow(&mut self, id: EntityId, world: &str) {
        let Some(shot) = self.entities.all.get(&id).and_then(|e| e.shot.as_ref()) else {
            return;
        };
        let item = shot.arrow.as_ref().and_then(|a| a.item.clone());
        // A trident goes back to nobody but its thrower.
        let only = shot.owner.filter(|_| shot.kind == Thrown::Trident);
        let body = shot.flight.body();
        let taker = self.players.iter().find(|&(_, &player)| {
            let reaches = self.player_box(world, player).is_some_and(|own| {
                let grown = Aabb {
                    min: [0, 1, 2].map(|a| own.min[a] - REACH[a]),
                    max: [0, 1, 2].map(|a| own.max[a] + REACH[a]),
                };
                grown.intersects(&body)
            });
            let creative = || {
                let mode = self.worlds.client_of(player).map(|c| c.mode);
                mode == Some(GameMode::Creative)
            };
            reaches && only.is_none_or(|o| o == player) && (item.is_some() || creative())
        });
        let Some((&collector, &player)) = taker else {
            return;
        };
        if let Some(item) = item
            && self.game_mode(player) != GameMode::Creative
        {
            let name = item.kind.name.clone();
            if self.store(player, item).is_some() {
                return;
            }
            self.count(player, StatType::PickedUp, &name, 1);
            self.show_window(player);
        }
        self.entities.drops.collected.push(Collected {
            world: world.to_owned(),
            entity: id,
            collector,
            amount: 1,
        });
        self.remove_entity(id);
    }

    /// The arrow met a player or a mob.
    pub(super) fn arrow_hit(&mut self, id: EntityId, mut shot: Box<Shot>, target: EntityId) {
        let Some(world) = self.entities.all.get(&id).map(|e| e.world.clone()) else {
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
        let cart = self.tnt_carts(&world).into_iter().find(|c| c.0 == target);
        if let Some((_, number, _)) = cart {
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
        // ponytail: a mob only takes the arrow, until mobs have health (issue 207).
        if !self.members.contains_key(&target) {
            return self.end_or_pierce(id, shot, pierces);
        }
        let hit = Projectile {
            attacker: shot.owner,
            velocity: shot.flight.velocity,
            kind: "arrow",
            amount,
            knocks_back: false,
            shove: shove(shot.flight.velocity, enchanted.knockback),
        };
        if self.projectile_hit(target, &hit) {
            if let Some(owner) = shot.owner.filter(|&o| o != target) {
                self.sound_to(owner, "entity.arrow.hit_player");
            }
            if enchanted.burning {
                self.ignite(target, FLAME_SECONDS);
            }
            return self.end_or_pierce(id, shot, pierces);
        }
        // Who cannot be hurt now sends it back.
        shot.flight.velocity = shot.flight.velocity.map(|v| v * -0.2);
        shot.left_owner = true;
        self.keep_shot(id, shot);
    }
}

impl State {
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
