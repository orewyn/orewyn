//! The bullet of a shulker, as vanilla's `ShulkerBullet`: it follows its target one axis at
//! a time and gives Levitation where it hits. A player's hit, a shot or a blast takes it
//! down ([ADR-2876](../../../../docs/adr/ADR-2876-plugins-shoot-shulker-bullets.md)).

use orewyn_shared::world::SavedBullet;
use orewyn_shared::world::physics::Aabb;
use orewyn_shared::world::ticks::TickRandom;

use super::launch::unit;
use super::seek::Seek;
use super::{Hit, Shot, Thrown};
use crate::kernel::melee::{OnHit, Projectile};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::vehicle::Harm;
use crate::model::{Difficulty, Effect, EffectInstance, GameMode, SoundCategory};

const DAMAGE: f32 = 4.0;
/// The ticks of Levitation that it gives.
const FLOATS: i32 = 200;
/// What it falls by a tick once it has lost its target.
const FALLS: f64 = 0.04;
/// The box of a bullet, and how much a client grows it for a click.
const SIZE: f64 = 0.3125;
const PICK: f64 = 1.0;
/// Keeps the random source of bullets apart from those of the ticks.
const SALT: u64 = 0x5_4b1e;

impl Shot {
    /// What a chunk holds of the way of a bullet; `None` for every other shot.
    pub(super) fn bullet_record(&self) -> Option<SavedBullet> {
        let way = || self.seek.as_ref().map(|s| s.saved()).unwrap_or_default();
        (self.kind == Thrown::ShulkerBullet).then(way)
    }
}

impl State {
    /// What a bullet that leaves `start` for `target` knows about its way.
    pub(super) fn seek(&self, world: &str, start: [f64; 3], target: EntityId) -> Option<Box<Seek>> {
        let body = self.body_box(world, target)?;
        let chunks = self.chunks.get(world)?;
        let uuid = self.uuid_of(target);
        let uuid = uuid.or_else(|| self.entities.all.get(&target).map(|e| e.uuid))?;
        let mut random = TickRandom::new(&[self.tick, SALT, self.projectiles.made.last(world)]);
        let mut seek = Box::new(Seek::new(uuid));
        seek.turn(chunks, start, &body, &mut || unit(&mut random));
        Some(seek)
    }

    /// The box of whom `seek` is after.
    fn seek_box(&self, world: &str, seek: &Seek) -> Option<Aabb> {
        self.body_box(world, self.any_by_uuid(seek.target)?)
    }

    /// The box of `id` if it is a bullet that can still be taken down: one whose hit waits
    /// for the plugins is past that.
    pub(super) fn bullet_box(&self, id: EntityId) -> Option<Aabb> {
        let e = self.entities.all.get(&id)?;
        let shot = e.shot.as_ref()?;
        (shot.kind == Thrown::ShulkerBullet && !shot.wait.waiting)
            .then(|| Aabb::of_entity(e.position.into(), SIZE, SIZE))
    }

    /// Takes down the bullet `id`, if it is one that still can be.
    pub(crate) fn take_down(&mut self, id: EntityId) {
        let there = self.bullet_box(id).and_then(|_| self.entities.all.get(&id));
        let Some((world, at)) = there.map(|e| (e.world().clone(), e.position)) else {
            return;
        };
        self.remove_entity(id);
        let sound = "entity.shulker_bullet.hurt";
        self.sound_near(&world, at, sound, SoundCategory::Hostile, (1.0, 1.0));
        self.particles_near(&world, "crit", at, ([0.2; 3], 0.0), 15);
    }

    /// Steers a bullet before its move. `false` for one that is gone, as all are in peaceful.
    pub(super) fn steer_bullet(&mut self, id: EntityId, world: &str, shot: &mut Shot) -> bool {
        if shot.kind != Thrown::ShulkerBullet {
            return true;
        }
        if self.difficulty_of(world) == Difficulty::Peaceful {
            self.remove_entity(id);
            return false;
        }
        let there = shot.seek.as_ref().and_then(|s| self.seek_box(world, s));
        if let Some(seek) = shot.seek.as_mut().filter(|_| there.is_some()) {
            seek.steer(&mut shot.flight.velocity);
        } else {
            // It drops its target and falls.
            shot.seek = None;
            shot.flight.numbers.gravity = FALLS;
        }
        true
    }

    /// Picks the next way of a bullet after its move, when it is time.
    pub(super) fn turn_bullet(&self, id: EntityId, world: &str, shot: &mut Shot) {
        let position = shot.flight.position;
        let Some(seek) = shot.seek.as_mut() else {
            return;
        };
        let body = self.seek_box(world, seek);
        let Some((body, chunks)) = body.zip(self.chunks.get(world)) else {
            return;
        };
        let mut random = TickRandom::new(&[self.tick, SALT, id.0]);
        seek.after_move(chunks, position, &body, &mut || unit(&mut random));
    }

    /// Ends the bullet where it met `target`, or the block of `hit`.
    pub(super) fn bullet_hit(
        &mut self,
        id: EntityId,
        shot: &Shot,
        hit: Hit,
        target: Option<EntityId>,
    ) {
        let Some(world) = self.entities.all.get(&id).map(|e| e.world().clone()) else {
            return;
        };
        self.remove_entity(id);
        if let Some(target) = target {
            let blow = Projectile {
                attacker: shot.owner,
                direct: Some(shot.kind.entity()),
                velocity: shot.flight.velocity,
                kind: "mob_projectile",
                amount: DAMAGE,
                knocks_back: true,
                shove: None,
            };
            let on_hit = OnHit {
                effects: vec![EffectInstance::new(Effect::Levitation, 0, FLOATS)],
                ..OnHit::default()
            };
            self.projectile_hit_then(target, &blow, on_hit);
            self.harm_vehicle(&world, target, Harm::hit(DAMAGE, shot.owner));
            self.hit_crystal(&world, target, shot.owner);
            self.hit_hanging(&world, target, shot.owner, false);
        }
        if matches!(hit, Hit::Block(_)) {
            let at = shot.flight.position;
            self.particles_near(&world, "explosion", at, ([0.2; 3], 0.0), 2);
            let sound = "entity.shulker_bullet.hit";
            self.sound_near(&world, at, sound, SoundCategory::Hostile, (1.0, 1.0));
        }
    }

    /// The attack packet of a player on a shulker bullet, which takes it down. `false` if
    /// `target` is none.
    pub(crate) fn swat_bullet(&mut self, player: EntityId, target: EntityId) -> bool {
        let Some(e) = self.entities.all.get(&target) else {
            return false;
        };
        let shot = e.shot.as_ref();
        if shot.is_none_or(|s| s.kind != Thrown::ShulkerBullet) {
            return false;
        }
        let world = e.world();
        let may = self.members.get(&player) == Some(world)
            && self.mode_of(player) != GameMode::Spectator
            && !self.deaths.is_dead(player)
            && self
                .bullet_box(target)
                .is_some_and(|body| self.attack_reaches(player, body.shrunk(-PICK)));
        if may {
            self.take_down(target);
        }
        true
    }
}
