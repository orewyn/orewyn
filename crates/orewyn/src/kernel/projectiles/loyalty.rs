//! A thrown trident with Loyalty flies back to its thrower once it has hit something, as
//! vanilla's `ThrownTrident.tick`.

use super::Shot;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{GameMode, MetadataValue, SoundCategory};

/// The metadata indexes of an arrow's flags and of whether it sticks, and the flag of one
/// that passes through blocks.
const FLAGS: u8 = 8;
const IN_GROUND: u8 = 10;
const NO_PHYSICS: i8 = 2;

impl Shot {
    /// Whether it is on its way back, or starts to be now.
    pub(super) fn returns(&self) -> bool {
        let arrow = self.arrow.as_ref();
        arrow.is_some_and(|a| a.spent && a.enchanted.loyalty > 0)
    }
}

impl State {
    /// Finds the thrower, who is another entity after leaving and coming back. A trident
    /// with nobody to come back to flies and sticks as any, and starts anew later.
    pub(super) fn find_owner(&mut self, id: EntityId, shot: &mut Shot) {
        if let Some(thrower) = shot.thrower {
            shot.owner = self.players.get(&thrower).copied();
        }
        if shot.owner.is_none()
            && let Some(arrow) = shot.arrow.as_mut().filter(|a| a.enchanted.returning)
        {
            arrow.enchanted.returning = false;
            if let Some(e) = self.entities.all.get_mut(&id) {
                e.describe(vec![(FLAGS, MetadataValue::Byte(0))]);
            }
        }
    }

    /// One tick of the way back, which no block stops.
    pub(super) fn step_return(&mut self, id: EntityId, world: &str, mut shot: Box<Shot>) {
        let owner = shot.owner.filter(|&o| {
            self.members.get(&o).is_some_and(|w| w == world)
                && !self.deaths.is_dead(o)
                && self.game_mode(o) != GameMode::Spectator
        });
        let at = owner.and_then(|o| Some((o, self.activity.positions.get(&o)?.block())));
        let Some((owner, [x, y, z])) = at else {
            // With nobody to return to, the trident drops.
            if let Some(item) = shot.arrow.and_then(|a| a.item) {
                #[expect(clippy::cast_possible_truncation, reason = "a block coordinate")]
                let pos = shot.flight.position.map(|v| v.floor() as i32);
                self.drop_from_block(world, pos, item);
            }
            return self.remove_entity(id);
        };
        let eyes = self.eyes_of(owner);
        let Some(arrow) = &mut shot.arrow else {
            return;
        };
        let pull = f64::from(arrow.enchanted.loyalty);
        let starts = !arrow.enchanted.returning;
        arrow.enchanted.returning = true;
        arrow.shakes = 0;
        let from = shot.flight.position;
        let way = [x - from[0], y + eyes - from[1], z - from[2]];
        let length = way.iter().map(|v| v * v).sum::<f64>().sqrt().max(1.0e-4);
        let velocity: [f64; 3] =
            std::array::from_fn(|a| shot.flight.velocity[a] * 0.95 + way[a] / length * 0.05 * pull);
        let lifted = [from[0], from[1] + way[1] * 0.015 * pull, from[2]];
        shot.flight.position = std::array::from_fn(|a| lifted[a] + velocity[a]);
        shot.flight.velocity = velocity;
        shot.flight.stuck = false;
        if starts {
            if let Some(e) = self.entities.all.get_mut(&id) {
                e.describe(vec![
                    (FLAGS, MetadataValue::Byte(NO_PHYSICS)),
                    (IN_GROUND, MetadataValue::Bool(false)),
                ]);
            }
            let sound = "item.trident.return";
            self.sound_near(world, from, sound, SoundCategory::Neutral, (10.0, 1.0));
        }
        self.keep_shot(id, shot);
        self.pick_up_arrow(id, world);
    }
}
