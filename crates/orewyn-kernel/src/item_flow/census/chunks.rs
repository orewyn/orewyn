//! The count of what the loaded chunks hold.

use std::collections::BTreeMap;

use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::{ChunkPos, PlacedBody};
use uuid::Uuid;

use super::Census;
use crate::kernel::chunks::WorldChunks;
use crate::kernel::item_flow::Holder;
use crate::kernel::item_flow::tally::{Held, count};
use crate::kernel::tick::State;
use crate::model::item::ItemStack;

fn middle([x, y, z]: Pos) -> [f64; 3] {
    [x, y, z].map(|c| f64::from(c) + 0.5)
}

impl State {
    /// The blocks, minecarts, boats, stands and frames of the loaded chunks.
    pub(super) fn count_chunks(
        &self,
        census: &mut Census,
        mut cache: BTreeMap<(String, Pos), (Vec<u8>, Held)>,
    ) {
        for (world, chunks) in &self.chunks {
            census.worlds.insert(world.clone());
            let full = chunks.full_positions();
            census.chunks.extend(full.map(|p| (world.clone(), p)));
            self.count_blocks(world, chunks, &mut cache, census);
            self.count_vehicles(world, chunks, census);
            self.count_placed(world, chunks, census);
        }
    }

    fn count_blocks(
        &self,
        world: &str,
        chunks: &WorldChunks,
        cache: &mut BTreeMap<(String, Pos), (Vec<u8>, Held)>,
        census: &mut Census,
    ) {
        for pos in chunks.block_entity_positions() {
            if chunks.full(ChunkPos::of_block(pos[0], pos[2])).is_none() {
                continue;
            }
            let held = self.block_held(world, pos, cache, census);
            if !held.is_empty() {
                let holder = Holder::Block(world.to_owned(), pos);
                census.put(holder, world, middle(pos), held);
            }
        }
    }

    /// The minecarts and boats.
    fn count_vehicles(&self, world: &str, chunks: &WorldChunks, census: &mut Census) {
        let items = &self.inventories.data;
        for (id, cart) in chunks.carts.iter() {
            let holder = Holder::Entity(crate::kernel::minecart::Carts::uuid(world, id));
            let held = cart.contents(items).items;
            census.add(
                items,
                holder,
                world,
                cart.position,
                held.iter().map(|(_, s)| s),
            );
        }
        for (id, boat) in chunks.boats.iter() {
            let holder = Holder::Entity(crate::kernel::boat::Boats::uuid(world, id));
            let held = boat.contents(items).items;
            census.add(
                items,
                holder,
                world,
                boat.position,
                held.iter().map(|(_, s)| s),
            );
        }
    }

    /// The stands and frames, which only a format of items can read.
    fn count_placed(&self, world: &str, chunks: &WorldChunks, census: &mut Census) {
        let items = &self.inventories.data;
        let Some(format) = &items.format else {
            return;
        };
        for placed in chunks.placed_chunks() {
            for entity in placed.placed.iter().flatten() {
                let nbt: &[Vec<u8>] = match &entity.body {
                    PlacedBody::Stand(stand) => &stand.equipment,
                    PlacedBody::Frame(frame) => std::slice::from_ref(&frame.item),
                    _ => &[],
                };
                let stacks: Vec<ItemStack> = nbt
                    .iter()
                    .filter(|n| !n.is_empty())
                    .filter_map(|n| format.read_stack(&items.table, n))
                    .collect();
                let holder = Holder::Entity(Uuid::from_bytes(entity.uuid));
                census.add(items, holder, world, entity.position.into(), &stacks);
            }
        }
    }

    /// What one block entity holds. One that a timer works on keeps its slots outside its
    /// bytes, and is read each time.
    fn block_held(
        &self,
        world: &str,
        pos: Pos,
        cache: &mut BTreeMap<(String, Pos), (Vec<u8>, Held)>,
        census: &mut Census,
    ) -> Held {
        let inventories = &self.inventories;
        let key = (world.to_owned(), pos);
        let timed = inventories.furnaces.get(world, pos).is_some()
            || inventories.stands.get(world, pos).is_some()
            || inventories.campfires.contains_key(&key);
        if timed {
            let data = self.read_container(world, pos);
            return count(&inventories.data, data.items.iter().map(|(_, s)| s));
        }
        let Some(nbt) = self.chunks.get(world).and_then(|c| c.block_entity(pos)) else {
            return Held::new();
        };
        let known = cache.remove(&key).filter(|(bytes, _)| bytes == nbt);
        let entry = known.unwrap_or_else(|| {
            let format = inventories.data.format.as_ref();
            let data = format.map(|f| f.read(&inventories.data.table, nbt));
            let held = data.map(|d| count(&inventories.data, d.items.iter().map(|(_, s)| s)));
            (nbt.to_vec(), held.unwrap_or_default())
        });
        let held = entry.1.clone();
        census.blocks.insert(key, entry);
        held
    }
}
