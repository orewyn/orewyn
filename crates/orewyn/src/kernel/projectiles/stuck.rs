//! An arrow or a trident that sticks in a block: it falls when the block goes, and players
//! pick it up.

use std::sync::Arc;

use orewyn_shared::world::physics::Aabb;

use super::bow::FLAGS;
use super::{Shot, Thrown, step::Blocks};
use crate::kernel::drops::Collected;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::statistics::StatType;
use crate::model::{GameMode, MetadataValue};

/// The metadata index of whether an arrow sticks in a block.
const IN_GROUND: u8 = 10;
/// How far the box of a player grows to pick something up: to the sides and up or down.
const REACH: [f64; 3] = [1.0, 0.5, 1.0];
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
}
