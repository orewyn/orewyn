//! What a save takes of the box.

use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::physics::Aabb;
use orewyn_shared::world::{ChunkPos, PlacedBody, SavedPlaced};

use super::shape::{block_of, dormant_box, moved, placed_box};
use crate::kernel::entities::target_size;
use crate::kernel::tick::State;
use crate::model::{StructureEntity, StructureThing};

/// The chunks around the box whose entities may reach into it: no hit box is wider.
const REACH: i32 = 1;

impl State {
    /// The entities whose hit box meets the box of `size` at `origin`, with `Pos` from
    /// the corner and their riders in them.
    pub(in crate::kernel::structure_blocks) fn entities_of(
        &self,
        world: &str,
        origin: Pos,
        size: [i32; 3],
    ) -> Vec<StructureEntity> {
        let (Some(format), Some(chunks)) = (self.container_format(world), self.chunks.get(world))
        else {
            return Vec::new();
        };
        let Some(blocks) = chunks.registry() else {
            return Vec::new();
        };
        let min = origin.map(f64::from);
        let area = Aabb {
            min,
            max: [0, 1, 2].map(|i| min[i] + f64::from(size[i])),
        };
        let found = self
            .stored_in(world, origin, size)
            .into_iter()
            .chain(self.running_in(world, &area));
        found
            .filter(|(body, _)| body.intersects(&area))
            .filter_map(|(_, mut thing)| {
                let at = block_of(&thing);
                let block = [0, 1, 2].map(|i| at[i] - origin[i]);
                moved(&mut thing, |p| [0, 1, 2].map(|i| p[i] - min[i]));
                let nbt = format.write_entity(&thing, blocks)?;
                Some(StructureEntity { block, nbt })
            })
            .collect()
    }

    /// What the chunks around the box hold themselves, each with its hit box.
    fn stored_in(&self, world: &str, origin: Pos, size: [i32; 3]) -> Vec<(Aabb, StructureThing)> {
        let Some(chunks) = self.chunks.get(world) else {
            return Vec::new();
        };
        let low = ChunkPos::of_block(origin[0], origin[2]);
        let high = ChunkPos::of_block(origin[0] + size[0] - 1, origin[2] + size[2] - 1);
        let mut found = Vec::new();
        for x in low.x - REACH..=high.x + REACH {
            for z in low.z - REACH..=high.z + REACH {
                let pos = ChunkPos { x, z };
                let placed = chunks.full(pos).and_then(|c| c.placed.clone());
                for one in placed.iter().flatten() {
                    let body = placed_box(one, self.hanging_size(one));
                    found.push((body, StructureThing::Placed(one.clone())));
                }
                for one in chunks.dormant(pos) {
                    let entity = StructureThing::Entity(Box::new(one.clone()));
                    found.push((dormant_box(one), entity));
                }
            }
        }
        found
    }

    /// The minecarts, blocks in the air and other entities that run near `area`.
    fn running_in(&self, world: &str, area: &Aabb) -> Vec<(Aabb, StructureThing)> {
        let Some(chunks) = self.chunks.get(world) else {
            return Vec::new();
        };
        let carts = chunks.carts.all_saved().map(|c| {
            let body = Aabb::of_entity(c.position, 0.98, 0.7);
            (body, StructureThing::Cart(c))
        });
        let falls = chunks.falls.all_saved().map(|f| {
            let body = Aabb::of_entity(f.position, 0.98, 0.98);
            (body, StructureThing::Fall(f))
        });
        // Those that ride go with their vehicle.
        let others = self.entities.all.iter().filter_map(|(&id, e)| {
            if e.world != world || e.vehicle.is_some() || !self.is_saved(id) {
                return None;
            }
            let kind = e.kind.info()?.name;
            let (width, height) = target_size(kind, e).unwrap_or_default();
            let body = Aabb::of_entity(e.position, width, height);
            // A record is dear, so only what meets the box is recorded.
            let record = body.intersects(area).then(|| self.record(id)).flatten()?;
            Some((body, StructureThing::Entity(Box::new(record))))
        });
        carts.chain(falls).chain(others).collect()
    }

    /// The blocks that a hanging entity spans, wide and high.
    pub(super) fn hanging_size(&self, placed: &SavedPlaced) -> [u8; 2] {
        let PlacedBody::Painting { variant, .. } = &placed.body else {
            return [1, 1];
        };
        let kinds = &self.player_settings.items.paintings;
        let kind = kinds.iter().find(|k| *k.name == *variant.as_str());
        kind.map_or([1, 1], |k| [k.width, k.height])
    }
}
