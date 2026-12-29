//! A player who hits a redirectable projectile sends it the way they look, as vanilla's
//! `Player.deflectProjectile`.

use orewyn_shared::world::physics::Aabb;

use super::launch::RADIANS;
use super::step::facing;
use super::{Shot, Thrown};
use crate::kernel::combat::{cos, sin};
use crate::kernel::entities::target_size;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{GameMode, SoundCategory};

/// The way that a player with `yaw` and `pitch` looks, one block long.
fn way([yaw, pitch]: [f32; 2]) -> [f64; 3] {
    let (yaw, pitch) = (f64::from(yaw * RADIANS), f64::from(pitch * RADIANS));
    [
        f64::from(-sin(yaw) * cos(pitch)),
        f64::from(-sin(pitch)),
        f64::from(cos(yaw) * cos(pitch)),
    ]
}

impl State {
    /// Turns the projectile `target` that `player` hit, who then owns it. Returns whether
    /// it did.
    pub(crate) fn deflect(&mut self, player: EntityId, target: EntityId) -> bool {
        let Some(world) = self.members.get(&player) else {
            return false;
        };
        // `ponytail:` of vanilla's `#redirectable_projectile` only the wind charge flies here.
        // Upgrade path: fireballs and breeze wind charges, with what shoots them.
        let found = self.entities.all.get(&target).filter(|e| {
            let turns = |s: &Shot| s.kind == Thrown::WindCharge && s.calm == 0;
            e.world() == world && e.shot.as_deref().is_some_and(turns)
        });
        let size = found.and_then(|e| Some((e.position, target_size(e.kind.info()?.name, e)?)));
        let Some((position, (width, height))) = size else {
            return false;
        };
        let body = Aabb::of_entity(position, width, height);
        if self.mode_of(player) == GameMode::Spectator
            || self.deaths.is_dead(player)
            || !self.attack_reaches(player, body)
        {
            return false;
        }
        let thrower = self.uuid_of(player);
        let Some(at) = self.activity.positions.get(&player).copied() else {
            return false;
        };
        let world = world.clone();
        let velocity = way([at.yaw, at.pitch]);
        if let Some(e) = self.entities.all.get_mut(&target)
            && let Some(shot) = e.shot.as_mut()
        {
            shot.owner = Some(player);
            shot.thrower = thrower;
            shot.flight.velocity = velocity;
            e.velocity = velocity;
            e.rotation = facing(velocity);
            e.pushed = true;
        }
        let sound = "entity.player.attack.nodamage";
        self.sound_near(&world, at.block(), sound, SoundCategory::Player, (1.0, 1.0));
        true
    }
}
