//! Whether an open screen still counts.

use super::Holding;
use super::container::Kind;
use super::layout::Open;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// The farthest that a player stays from the middle of an open container.
const REACH: f64 = 8.0;

impl State {
    /// Closes the screens of the players who can no longer use a lid or a cart that they
    /// opened, as vanilla does each tick: it is gone or they are too far from it.
    pub(crate) fn shut_lost_lids(&mut self) {
        let lost: Vec<EntityId> = self
            .inventories
            .players
            .iter()
            .filter(|(player, inventory)| {
                inventory.open.as_ref().is_some_and(|open| {
                    // The screen of a vehicle closes once it is gone, too.
                    let lid = self.chunks.get(&open.world);
                    // As the screen of a lectern closes once its book is gone.
                    let counted = open.vehicle.is_some()
                        || matches!(open.kind, Kind::Lectern | Kind::Merchant(_))
                        || lid.is_some_and(|c| c.counts_openers(open.used));
                    counted && !self.still_valid(**player, open)
                })
            })
            .map(|(player, _)| *player)
            .collect();
        for player in lost {
            self.close_screen(player, true);
        }
    }

    /// Whether the open screen still shows what is there and the player still stands by it.
    pub(super) fn still_valid(&self, player: EntityId, open: &Open) -> bool {
        if let Some(held) = open.vehicle {
            return match held {
                Holding::Cart(n) => self.cart_screen_reaches(player, &open.world, n),
                Holding::Boat(n) => self.boat_screen_reaches(player, &open.world, n),
                Holding::Mount(mob) => {
                    self.mount_screen_reaches(player, &open.world, mob, open.kind)
                }
            };
        }
        if let Kind::Merchant(villager) = open.kind {
            return self
                .merchant_box(player, &open.world, villager)
                .is_some_and(|hit| self.screen_reaches(player, hit));
        }
        if open.free {
            return self.members.get(&player) == Some(&open.world);
        }
        let same = self.members.get(&player) == Some(&open.world)
            && self
                .container_at(&open.world, open.used)
                .is_some_and(|(kind, at)| kind == open.kind && at == open.at)
            && (open.kind != Kind::Lectern || self.has_book(&open.world, open.used));
        let near = self.activity.positions.get(&player).is_some_and(|p| {
            let [x, y, z] = open.used.map(|v| f64::from(v) + 0.5);
            let (dx, dy, dz) = (p.x - x, p.y + 1.62 - y, p.z - z);
            dx * dx + dy * dy + dz * dz <= REACH * REACH
        });
        same && near
    }
}
