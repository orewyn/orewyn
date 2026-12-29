//! Boats, minecarts and placed entities as vehicles of riders. None is an entity of the store:
//! each lives with its chunk
//! ([ADR-0818](../../../../docs/adr/ADR-0818-plugins-seat-riders-on-boats-and-minecarts.md),
//! [ADR-2616](../../../../docs/adr/ADR-2616-the-world-keeps-the-cushions-that-plugins-place.md)).

use orewyn_shared::world::PlacedBody;
use uuid::Uuid;

use super::Hull;
use crate::kernel::boat::{self, Boats};
use crate::kernel::minecart::{self, Carts};
use crate::kernel::store::EntityId;
use crate::kernel::structure_blocks::{placed_box, placed_size};
use crate::kernel::tick::State;

/// Where a rider of a minecart sits above the foot of the cart, as in vanilla.
const CART_SEAT: f64 = 0.1875;

/// The type of a placed entity, with the namespace.
const fn full_kind(body: &PlacedBody) -> &'static str {
    match body {
        PlacedBody::Stand(_) => "minecraft:armor_stand",
        PlacedBody::Frame(f) if f.glowing => "minecraft:glow_item_frame",
        PlacedBody::Frame(_) => "minecraft:item_frame",
        PlacedBody::Painting { .. } => "minecraft:painting",
        PlacedBody::Crystal { .. } => "minecraft:end_crystal",
        PlacedBody::Cushion { .. } => "minecraft:cushion",
    }
}

/// A boat, minecart or placed entity as its riders need it.
pub(crate) struct Loose {
    pub world: String,
    /// Its entity type, with the namespace.
    pub kind: &'static str,
    pub uuid: Uuid,
    pub hull: Hull,
}

impl State {
    /// The number that clients know the boat, minecart or placed entity with `uuid` by.
    /// Nothing for one that no tick has tracked yet.
    pub(crate) fn loose_by_uuid(&self, uuid: Uuid) -> Option<EntityId> {
        self.chunks.iter().find_map(|(world, chunks)| {
            let boat = || {
                let number = chunks.boats.find(world, uuid)?;
                self.tracking.boat_id(world, number)
            };
            let cart = chunks.carts.find(world, uuid);
            cart.and_then(|number| self.tracking.cart_id(world, number))
                .or_else(boat)
                .or_else(|| self.placed_number(world, uuid.into_bytes()))
        })
    }

    /// The boat, minecart or placed entity that clients know as `id`, while it is there.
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
        let Some((world, number)) = self.tracking.cart_world(id) else {
            return self.loose_placed(id);
        };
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

    fn loose_placed(&self, id: EntityId) -> Option<Loose> {
        let (world, uuid) = self.tracking.placed_of(id)?;
        let placed = self.placed_by_uuid(world, uuid)?;
        let size = self.hanging_size(&placed);
        let [width, height] = placed_size(&placed, size);
        let body = placed_box(&placed, size);
        let [x, _, z] = placed.position;
        Some(Loose {
            world: world.to_owned(),
            kind: full_kind(&placed.body),
            uuid: Uuid::from_bytes(uuid),
            hull: Hull {
                position: [x, body.min[1], z],
                width,
                height,
            },
        })
    }

    /// Seats a player or an entity on a boat, minecart or placed entity, however many sit
    /// there.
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
