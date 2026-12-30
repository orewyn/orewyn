//! An arrow or a trident that sticks in a block: it falls when the block goes, and players
//! pick it up.

use std::sync::Arc;

use orewyn_shared::world::physics::Aabb;

use super::bow::FLAGS;
use super::{Shot, step::Blocks};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::MetadataValue;

/// The metadata index of whether an arrow sticks in a block.
const IN_GROUND: u8 = 10;
/// Ticks in a block after which a trident has done its damage.
const SPENT_AFTER: u32 = 4;
/// Ticks that an arrow sticks before it is gone.
const LIFE: u32 = 1200;

impl State {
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
            min: here.map(|v| v - 0.06).into(),
            max: here.map(|v| v + 0.06).into(),
        };
        let loose = physics.is_free(&Blocks(chunks), around);
        let Some(arrow) = &mut shot.arrow else {
            return;
        };
        arrow.shakes = arrow.shakes.saturating_sub(1);
        arrow.stuck_for += 1;
        arrow.spent |= arrow.stuck_for > SPENT_AFTER;
        self.wear_off(id, &mut shot);
        let Some(arrow) = &mut shot.arrow else {
            return;
        };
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
}
