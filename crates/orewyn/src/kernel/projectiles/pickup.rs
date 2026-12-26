//! Who takes a stuck arrow or trident, or the trident that comes back
//! ([ADR-0423](../../../../../docs/adr/ADR-0423-arrows-and-tridents-raise-the-item-events.md)).

use orewyn_shared::world::physics::Aabb;

use super::{Shot, Thrown};
use crate::kernel::drops::Collected;
use crate::kernel::item_events::PICKUP;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::GameMode;
use crate::model::statistics::StatType;

/// How far the box of a player grows to pick something up: to the sides and up or down.
const REACH: [f64; 3] = [1.0, 0.5, 1.0];

impl State {
    /// Gives a stuck arrow to the first player that touches it. A plugin that watches
    /// `pickup-item` decides first.
    pub(super) fn pick_up_arrow(&mut self, id: EntityId, world: &str) {
        let watched = self.watched(PICKUP);
        let Some(shot) = self.entities.all.get(&id).and_then(|e| e.shot.as_ref()) else {
            return;
        };
        let item = shot.arrow.as_ref().and_then(|a| a.item.as_ref());
        // Who was just refused, or has no room, leaves it to the next one.
        let taker = self.players.iter().find(|&(_, &player)| {
            self.may_take(world, shot, player)
                && self.touches(world, shot, player)
                && (!watched
                    || !self.refused_pickup(player, id)
                        && (self.worlds.client_of(player).map(|c| c.mode)
                            == Some(GameMode::Creative)
                            || item.is_some_and(|i| self.fits(player, i))))
        });
        let Some((&collector, &player)) = taker else {
            return;
        };
        if watched {
            // The one that only a creative player picks up carries no item to name.
            let bare = match shot.kind {
                Thrown::Trident => "minecraft:trident",
                _ => "minecraft:arrow",
            };
            let name = item.map_or_else(|| bare.into(), |i| i.kind.name.clone());
            self.hold_pickup(player, id, &name, 1);
        } else {
            self.take_arrow(id, world, collector, player);
        }
    }

    /// Takes an arrow whose pickup the plugins allowed, if it still can be taken. A trident
    /// on its way back moves too fast to ask for its reach again.
    pub(crate) fn apply_arrow_pickup(
        &mut self,
        player: EntityId,
        id: EntityId,
    ) -> Result<(), &'static str> {
        let gone = "the arrow is out of reach";
        let e = self.entities.all.get(&id).ok_or(gone)?;
        let shot = e.shot.as_ref().ok_or(gone)?;
        let arrow = shot.arrow.as_ref().ok_or(gone)?;
        let world = e.world().clone();
        let back = arrow.enchanted.returning;
        let waits = back || shot.flight.stuck && arrow.shakes == 0;
        if !waits || !self.may_take(&world, shot, player) {
            return Err(gone);
        }
        if !back && !self.touches(&world, shot, player) {
            return Err(gone);
        }
        let taker = self.players.iter().find(|&(_, &p)| p == player);
        let (&collector, _) = taker.ok_or(gone)?;
        if !self.take_arrow(id, &world, collector, player) {
            return Err("the inventory has no room");
        }
        Ok(())
    }

    /// A trident goes back to nobody but its thrower, and an arrow without an item only to
    /// a creative player.
    fn may_take(&self, world: &str, shot: &Shot, player: EntityId) -> bool {
        let only = shot.owner.filter(|_| shot.kind == Thrown::Trident);
        let item = shot.arrow.as_ref().and_then(|a| a.item.as_ref());
        let creative = || {
            let mode = self.worlds.client_of(player).map(|c| c.mode);
            mode == Some(GameMode::Creative)
        };
        self.members.get(&player).is_some_and(|w| w == world)
            && only.is_none_or(|o| o == player)
            && (item.is_some() || creative())
    }

    fn touches(&self, world: &str, shot: &Shot, player: EntityId) -> bool {
        let body = shot.flight.body();
        self.player_box(world, player).is_some_and(|own| {
            let grown = Aabb {
                min: [0, 1, 2].map(|a| own.min[a] - REACH[a]),
                max: [0, 1, 2].map(|a| own.max[a] + REACH[a]),
            };
            grown.intersects(&body)
        })
    }

    /// Puts the arrow's item into the inventory and removes the arrow. Returns whether it
    /// went.
    fn take_arrow(
        &mut self,
        id: EntityId,
        world: &str,
        collector: uuid::Uuid,
        player: EntityId,
    ) -> bool {
        let shot = self.entities.all.get(&id).and_then(|e| e.shot.as_ref());
        let item = shot.and_then(|s| s.arrow.as_ref()?.item.clone());
        if let Some(item) = item
            && self.game_mode(player) != GameMode::Creative
        {
            let name = item.kind.name.clone();
            if self.store(player, item).is_some() {
                return false;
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
        true
    }
}
