//! A rocket that a glider lights: it goes along with them, and their client takes the push.

use super::Shot;
use super::rocket::ROCKET;
use crate::kernel::combat::{cos, sin};
use crate::kernel::region::Position;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::ItemStack;
use crate::model::statistics::StatType;
use crate::model::{GameMode, Hand, MetadataValue};

/// The metadata index of the glider that a rocket is lit on.
const ATTACHED: u8 = 9;
/// Where the hand that lit it holds a rocket: aside of the glider.
const ASIDE: f64 = 0.5;

impl State {
    /// A glider lights the rocket in its hand, which pushes it on. Returns whether it did.
    pub(super) fn boost(
        &mut self,
        player: EntityId,
        hand: Hand,
        hotbar: u8,
        stack: &ItemStack,
    ) -> bool {
        if !self.body(player).stance.gliding {
            return false;
        }
        let Some(world) = self.members.get(&player).cloned() else {
            return false;
        };
        let Some(at) = self.activity.positions.get(&player).map(Position::block) else {
            return false;
        };
        let uuid = self.players.iter().find(|(_, e)| **e == player);
        let Some(&uuid) = uuid.map(|(uuid, _)| uuid) else {
            return false;
        };
        let (mut rocket, mut metadata) = self.rocket_of(stack);
        rocket.attached = true;
        metadata.push((ATTACHED, MetadataValue::AttachedTo(uuid)));
        if !self.spawn_rocket(&world, player, at, [0.0; 3], rocket, metadata) {
            return false;
        }
        self.count(player, StatType::Used, ROCKET, 1);
        if self.game_mode(player) != GameMode::Creative {
            self.inventory(player).use_one_of(hand, hotbar);
            self.show_window(player);
        }
        true
    }

    /// Moves a rocket with the glider that it pushes; false when the glider is gone.
    ///
    /// `ponytail:` it meets nothing on the way. Upgrade path: the hit test of the free ones.
    pub(super) fn follow_glider(&mut self, world: &str, shot: &mut Shot) -> bool {
        let Some(owner) = shot.owner.filter(|o| {
            self.members.get(o).is_some_and(|w| w == world) && !self.deaths.is_dead(*o)
        }) else {
            return false;
        };
        let Some(at) = self.activity.positions.get(&owner).copied() else {
            return false;
        };
        let gliding = self.body(owner).stance.gliding;
        let mut position = at.block();
        if gliding {
            // Vanilla's `getHandHoldingItemAngle` of the main hand.
            let yaw = f64::from((at.yaw + 90.0) * super::launch::RADIANS);
            position[0] += ASIDE * f64::from(cos(yaw));
            position[2] += ASIDE * f64::from(sin(yaw));
        }
        shot.flight.position = position;
        shot.flight.velocity = self.projectiles.inherited(owner, self.tick);
        true
    }
}
