//! The entities that are not in the store: minecarts, boats and placed entities (armour
//! stands, item frames, paintings and end crystals). Each lives with its chunk, and clients
//! know it by a number that tracking gave it. Selectors find them and plugins seat them
//! ([ADR-2734](../../../../../docs/adr/ADR-2734-selectors-and-riding-reach-chunk-entities.md)).

mod moving;

use std::collections::BTreeSet;

use orewyn_model::wire::{Nbt, NbtCompound};
use orewyn_shared::world::SavedPlaced;
use uuid::Uuid;

use crate::kernel::boat::{self, Boats};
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

    fn placed_entry(&self, world: &str, placed: &SavedPlaced) -> Chunked {
        Chunked {
            world: world.to_owned(),
            kind: crate::kernel::placed::kind(&placed.body),
            uuid: Uuid::from_bytes(placed.uuid),
            position: placed.position,
            rotation: placed.rotation,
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
        let (world, uuid) = self.placed_world(id)?;
        Some((world, Home::Placed(uuid)))
    }

    /// The minecart, boat or placed entity that clients know as `id`, while it is there.
    pub(crate) fn chunked(&self, id: EntityId) -> Option<Chunked> {
        let (world, home) = self.home(id)?;
        match home {
            Home::Cart(number) => self.cart_entry(&world, number),
            Home::Boat(number) => self.boat_entry(&world, number),
            Home::Placed(uuid) => {
                let placed = self.placed_by_uuid(&world, uuid)?;
                Some(self.placed_entry(&world, &placed))
            }
        }
    }

    /// Every minecart, boat and placed entity of the loaded chunks that a tick has tracked.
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

    /// The tags of its saved data, such as those of a map of vanilla.
    pub(crate) fn chunked_tags(&self, id: EntityId) -> BTreeSet<String> {
        let nbt = self.chunked_nbt(id).unwrap_or_default();
        let Ok(entity) = NbtCompound::decode_stored(&mut &*nbt) else {
            return BTreeSet::new();
        };
        let Some(Nbt::List(tags)) = entity.get("Tags") else {
            return BTreeSet::new();
        };
        let words = tags.items().iter().filter_map(Nbt::as_str);
        words.map(str::to_owned).collect()
    }
}
