//! A mob that throws a projectile back before it hits, as vanilla's
//! `ProjectileDeflection.REVERSE`
//! ([ADR-3190](../../../../docs/adr/ADR-3190-a-mob-that-throws-a-projectile-back-is-not-hit.md)).

use orewyn_shared::world::ticks::TickRandom;

use super::Shot;
use super::launch::{narrow, unit};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::SoundCategory;

/// What is left of its speed, turned the other way.
const BACK: f64 = -0.5;
/// The least that its look turns, in degrees, and how much more it can.
const TURN: (f32, f32) = (170.0, 20.0);
/// Keeps the random source of throws apart from those of the ticks and hits.
const SALT: u64 = 0x3190;

impl State {
    /// The entity type of the projectile `id`, which tells a spectral arrow from an arrow.
    pub(super) fn shot_type(&self, id: EntityId) -> &'static str {
        let kind = self.entities.all.get(&id).and_then(|e| e.kind.info());
        kind.map_or("", |k| k.name)
    }

    /// Sends `shot`, which `target` throws back, the way that it came.
    pub(super) fn throw_back(&mut self, id: EntityId, mut shot: Box<Shot>, target: EntityId) {
        let sound = self.throws_back(target, self.shot_type(id));
        let sound = sound.filter(|s| !s.is_empty()).map(str::to_owned);
        let Some(e) = self.entities.all.get(&id) else {
            return;
        };
        let (world, [yaw, pitch]) = (e.world().clone(), e.rotation);
        let mut random = TickRandom::new(&[self.tick, SALT, id.0]);
        let turn = TURN.0 + narrow(unit(&mut random)) * TURN.1;
        shot.flight.velocity = shot.flight.velocity.map(|v| v * BACK);
        shot.wait.thrown_back = Some(target);
        let at = shot.flight.position;
        let velocity = shot.flight.velocity;
        self.keep_shot(id, shot);
        if let Some(e) = self.entities.all.get_mut(&id) {
            e.rotation = [yaw + turn, pitch];
            (e.velocity, e.pushed, e.needs_sync) = (velocity, true, true);
        }
        if let Some(sound) = sound {
            self.sound_near(&world, at, &sound, SoundCategory::Hostile, (1.0, 1.0));
        }
    }
}
