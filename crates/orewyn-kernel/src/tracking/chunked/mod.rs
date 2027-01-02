//! The entities that are not in the store: minecarts, boats, placed entities (armour
//! stands, item frames, paintings and end crystals), falling blocks and primed TNT. Each lives with its chunk, and clients
//! know it by a number that tracking gave it. Selectors find them and plugins seat them
//! ([ADR-2734](../../../../../docs/adr/ADR-2734-selectors-and-riding-reach-chunk-entities.md)).
//! What is in the air is found by selectors only: no act or seat reaches it
//! ([ADR-3656](../../../../../docs/adr/ADR-3656-data-of-falling-blocks-and-tnt.md)).

mod act;
mod moving;
mod tags;

use orewyn_shared::world::SavedPlaced;
use uuid::Uuid;

use crate::kernel::boat::{self, Boats};
use crate::kernel::falling::{FALL_SIZE, Fallers};
use crate::kernel::minecart::{self, Carts};
use crate::kernel::store::EntityId;
use crate::kernel::structure_blocks::placed_size;
use crate::kernel::tick::State;
use crate::kernel::vehicle::Vehicle;
use crate::model::MetadataValue;

/// The entity data index of a custom name.
const CUSTOM_NAME: u8 = 2;

/// One minecart, boat or placed entity, as the last tick left it.
#[derive(Debug, Clone)]
pub(crate) struct Chunked {
    pub world: String,
    /// Its entity type without `minecraft:`.
    pub kind: &'static str,
    pub uuid: Uuid,
    pub position: [f64; 3],
    /// `[yaw, pitch]`.
    pub rotation: [f32; 2],
    /// The width and height of its box.
    pub size: [f64; 2],
}

/// Where a chunked entity is kept.
pub(super) enum Home {
    Cart(u64),
    Boat(u64),
    Placed([u8; 16]),
    Fall(u64),
}

impl State {
    fn boat_entry(&self, world: &str, number: u64) -> Option<Chunked> {
        let boat = self.chunks.get(world)?.boats.get(number)?;
        Some(Chunked {
            world: world.to_owned(),
            kind: boat.kind.id().trim_start_matches("minecraft:"),
            uuid: Boats::uuid(world, number),
            position: boat.position,
            rotation: [boat.yaw, boat.pitch],
            size: [boat::WIDTH, boat::HEIGHT],
        })
    }

    fn cart_entry(&self, world: &str, number: u64) -> Option<Chunked> {
        let cart = self.chunks.get(world)?.carts.get(number)?;
        Some(Chunked {
            world: world.to_owned(),
            kind: cart.kind.id().trim_start_matches("minecraft:"),
            uuid: Carts::uuid(world, number),
            position: cart.position,
            rotation: [cart.yaw, cart.pitch],
            size: [minecart::WIDTH, minecart::HEIGHT],
        })
    }

    fn fall_entry(&self, world: &str, number: u64) -> Option<Chunked> {
        let faller = self.chunks.get(world)?.falls.get(number)?;
        Some(Chunked {
            world: world.to_owned(),
            kind: if faller.fuse.is_some() {
                "tnt"
            } else {
                "falling_block"
            },
            uuid: Fallers::uuid(world, number),
            position: faller.position,
            rotation: [0.0; 2],
            size: [FALL_SIZE; 2],
        })
    }

    fn placed_entry(&self, world: &str, placed: &SavedPlaced) -> Chunked {
        Chunked {
            world: world.to_owned(),
            kind: crate::kernel::placed::kind(&placed.body),
            uuid: Uuid::from_bytes(placed.uuid),
            position: placed.position.into(),
            rotation: placed.rotation.into(),
            size: placed_size(placed, self.hanging_size(placed)),
        }
    }

    /// Where the entity that clients know as `id` is kept, and its world.
    pub(super) fn home(&self, id: EntityId) -> Option<(String, Home)> {
        if let Some((world, number)) = self.tracking.cart_world(id) {
            return Some((world, Home::Cart(number)));
        }
        if let Some((world, number)) = self.tracking.boat_world(id) {
            return Some((world, Home::Boat(number)));
        }
        if let Some((world, number)) = self.tracking.fall_world(id) {
            return Some((world, Home::Fall(number)));
        }
        let (world, uuid) = self.placed_world(id)?;
        Some((world, Home::Placed(uuid)))
    }

    /// The entity of a chunk that clients know as `id`, while it is there.
    pub(crate) fn chunked(&self, id: EntityId) -> Option<Chunked> {
        let (world, home) = self.home(id)?;
        match home {
            Home::Cart(number) => self.cart_entry(&world, number),
            Home::Boat(number) => self.boat_entry(&world, number),
            Home::Fall(number) => self.fall_entry(&world, number),
            Home::Placed(uuid) => {
                let placed = self.placed_by_uuid(&world, uuid)?;
                Some(self.placed_entry(&world, &placed))
            }
        }
    }

    /// Every entity of the loaded chunks that a tick has tracked.
    pub(crate) fn all_chunked(&self) -> Vec<(EntityId, Chunked)> {
        let mut all = Vec::new();
        for (world, chunks) in &self.chunks {
            all.extend(chunks.carts.iter().filter_map(|(number, _)| {
                let id = self.tracking.cart_id(world, number)?;
                Some((id, self.cart_entry(world, number)?))
            }));
            all.extend(chunks.boats.iter().filter_map(|(number, _)| {
                let id = self.tracking.boat_id(world, number)?;
                Some((id, self.boat_entry(world, number)?))
            }));
            all.extend(chunks.falls.iter().filter_map(|(number, _)| {
                let id = self.tracking.fall_id(world, number)?;
                Some((id, self.fall_entry(world, number)?))
            }));
            for chunk in chunks.placed_chunks() {
                all.extend(chunk.placed.iter().flatten().filter_map(|p| {
                    let id = self.placed_number(world, p.uuid)?;
                    Some((id, self.placed_entry(world, p)))
                }));
            }
        }
        all
    }

    /// The number that clients know the minecart, boat or placed entity with `uuid` by.
    pub(crate) fn chunked_id(&self, uuid: Uuid) -> Option<EntityId> {
        self.chunks.iter().find_map(|(world, chunks)| {
            let cart = chunks.carts.find(world, uuid);
            let boat = || {
                let number = chunks.boats.find(world, uuid)?;
                self.tracking.boat_id(world, number)
            };
            cart.and_then(|number| self.tracking.cart_id(world, number))
                .or_else(boat)
                .or_else(|| self.placed_number(world, uuid.into_bytes()))
        })
    }

    /// The stored entity NBT of one.
    fn chunked_nbt(&self, id: EntityId) -> Option<Vec<u8>> {
        let (world, home) = self.home(id)?;
        let chunks = self.chunks.get(&world)?;
        Some(match home {
            Home::Cart(number) => chunks.carts.get(number)?.nbt().to_vec(),
            Home::Boat(number) => chunks.boats.get(number)?.nbt().to_vec(),
            Home::Placed(uuid) => self.placed_by_uuid(&world, uuid)?.nbt,
            Home::Fall(number) => chunks.falls.get(number)?.nbt.clone(),
        })
    }

    /// The custom name in its saved data, without colour and style.
    pub(crate) fn chunked_name(&self, id: EntityId) -> Option<String> {
        let nbt = self.chunked_nbt(id).filter(|nbt| !nbt.is_empty())?;
        let kind = self.chunked(id)?.kind;
        let format = self.player_settings.items.format.as_ref()?;
        let data = format.appearance(kind, &nbt);
        data.into_iter().find_map(|data| match data {
            (CUSTOM_NAME, MetadataValue::OptionalText(name)) => Some(name.to_plain()),
            _ => None,
        })
    }
}
