//! Boats and minecarts as vehicles of riders. Neither is an entity of the store: each lives
//! with its chunk ([ADR-0780](../../../../docs/adr/ADR-0780-plugins-seat-riders-on-boats-and-minecarts.md)).

use uuid::Uuid;

use super::Hull;
use crate::kernel::boat::{self, Boats};
use crate::kernel::minecart::{self, Carts};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// Where a rider of a minecart sits above the foot of the cart, as in vanilla.
const CART_SEAT: f64 = 0.1875;

/// A boat or minecart as its riders need it.
pub(crate) struct Loose {
    pub world: String,
    /// Its entity type, which is also the item that places it.
    pub kind: &'static str,
    pub uuid: Uuid,
    pub hull: Hull,
}

impl State {
    /// The number that clients know the boat or minecart with `uuid` by. Nothing for one
    /// that no tick has tracked yet.
    pub(crate) fn loose_by_uuid(&self, uuid: Uuid) -> Option<EntityId> {
        self.chunks.iter().find_map(|(world, chunks)| {
            let boat = || {
                let number = chunks.boats.find(world, uuid)?;
                self.tracking.boat_id(world, number)
            };
            let cart = chunks.carts.find(world, uuid);
            cart.and_then(|number| self.tracking.cart_id(world, number))
                .or_else(boat)
        })
    }

    /// The boat or minecart that clients know as `id`, while it is there.
    pub(crate) fn loose(&self, id: EntityId) -> Option<Loose> {
        if let Some((world, number)) = self.tracking.boat_world(id) {
            let boat = self.chunks.get(&world)?.boats.get(number)?;
            let hull = Hull {
                position: boat.position,
                width: boat::WIDTH,
                height: boat::HEIGHT,
            };
            return Some(Loose {
                kind: boat.kind.id(),
                uuid: Boats::uuid(&world, number),
                hull,
                world,
            });
        }
        let (world, number) = self.tracking.cart_world(id)?;
        let cart = self.chunks.get(&world)?.carts.get(number)?;
        let hull = Hull {
            position: cart.position,
            width: minecart::WIDTH,
            height: minecart::HEIGHT,
        };
        Some(Loose {
            kind: cart.kind.id(),
            uuid: Carts::uuid(&world, number),
            hull,
            world,
        })
    }

    /// Seats a player or an entity on a boat or minecart, however many sit there.
    pub(super) fn sit_loose(&mut self, rider: EntityId, id: EntityId, vehicle: &Loose) {
        self.entities.riding.named(id, vehicle.kind, vehicle.uuid);
        if self.members.contains_key(&rider) {
            self.sit_on(rider, id, vehicle.hull, usize::MAX);
        } else if self.seat_mob(rider, id, usize::MAX) {
            self.entities.riding.moored(id, vehicle.hull);
        }
    }

    /// How far above the foot of a vehicle its riders sit, before the drop of a player.
    pub(super) fn seat_height(&self, vehicle: EntityId, hull: Hull) -> f64 {
        if self.tracking.cart_world(vehicle).is_some() {
            CART_SEAT
        } else {
            hull.height
        }
    }
}
