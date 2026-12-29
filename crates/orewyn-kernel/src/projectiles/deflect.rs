//! A player who hits a redirectable projectile sends it the way they look, as vanilla's
//! `Player.deflectProjectile`.

use orewyn_shared::world::physics::Aabb;

use super::launch::way_of;
use super::step::facing;
use super::{Shot, Thrown};
use crate::kernel::entities::target_size;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{GameMode, SoundCategory};

/// How much a client grows the box of one of these for a click, as vanilla's `getPickRadius`.
const PICK: f64 = 1.0;

/// Whether a hit can turn a shot of this kind.
///
/// `ponytail:` vanilla's `#redirectable_projectile` also lists the breeze wind charge, which
/// does not fly here yet. Upgrade path: with what shoots it.
const fn redirectable(shot: &Shot) -> bool {
    matches!(shot.kind, Thrown::WindCharge | Thrown::LargeFireball)
}

impl State {
    /// The attack of `player` on a redirectable projectile, which sends it the way the player
    /// looks, as that player's own, if it can be turned now. `false` if `target` is none.
    pub(crate) fn deflect(&mut self, player: EntityId, target: EntityId) -> bool {
        let Some(e) = self.entities.all.get(&target) else {
            return false;
        };
        let Some(shot) = e.shot.as_deref().filter(|s| redirectable(s)) else {
            return false;
        };
        // One whose hit waits for the plugins is past turning.
        let fixed = shot.calm > 0 || shot.wait.waiting;
        let size = e.kind.info().and_then(|k| target_size(k.name, e));
        let (world, position) = (e.world().clone(), e.position);
        let may = !fixed
            && self.members.get(&player) == Some(&world)
            && self.mode_of(player) != GameMode::Spectator
            && !self.deaths.is_dead(player)
            && size.is_some_and(|(width, height)| {
                let body = Aabb::of_entity(position, width, height).shrunk(-PICK);
                self.attack_reaches(player, body)
            });
        let at = self.activity.positions.get(&player).copied();
        let Some(at) = at.filter(|_| may) else {
            return true;
        };
        let thrower = self.uuid_of(player);
        if let Some(e) = self.entities.all.get_mut(&target)
            && let Some(shot) = e.shot.as_mut()
        {
            let velocity = way_of(at.yaw, at.pitch, 0.0);
            shot.flight.velocity = velocity;
            (shot.owner, shot.thrower, shot.left_owner) = (Some(player), thrower, false);
            shot.wait.passed.clear();
            e.rotation = facing(velocity);
            (e.velocity, e.pushed) = (velocity, true);
        }
        let sound = "entity.player.attack.nodamage";
        self.sound_near(&world, at.block(), sound, SoundCategory::Player, (1.0, 1.0));
        true
    }
}
