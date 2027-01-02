//! What a save takes of the box.

use crate::kernel::boat::{HEIGHT as BOAT_HEIGHT, WIDTH as BOAT_WIDTH};
use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::physics::Aabb;
use orewyn_shared::world::{PlacedBody, SavedPlaced};

use super::discard::{area_of, chunks_of};
use super::shape::{dormant_box, placed_box};
use crate::kernel::entities::target_size;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{StructureEntity, StructureThing};

impl State {
    /// The entities whose hit box meets the box of `size` at `origin`, with `Pos` from
    /// the corner and their riders in them.
    pub(crate) fn entities_of(
        &mut self,
        world: &str,
        origin: Pos,
        size: [i32; 3],
    ) -> Vec<StructureEntity> {
        let area = area_of(origin, size);
        let near = self.entities.all.close(world, &area);
        let (Some(format), Some(chunks)) = (self.container_format(world), self.chunks.get(world))
        else {
            return Vec::new();
        };
        let Some(blocks) = chunks.registry() else {
            return Vec::new();
        };
        let min = <[f64; 3]>::from(area.min);
        let found = self
            .stored_in(world, origin, size)
            .into_iter()
            .chain(self.running_in(world, &area, near));
        found
            .filter(|(body, _)| body.intersects(&area))
            .filter_map(|(_, mut thing)| {
                let at = thing.block();
                let block = [0, 1, 2].map(|i| at[i] - origin[i]);
                thing.moved(|p| [0, 1, 2].map(|i| p[i] - min[i]));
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
        let mut found = Vec::new();
        for pos in chunks_of(origin, size) {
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
        found
    }

    /// The minecarts, blocks in the air and other entities that run near `area`; `near` are
    /// those of the table.
    fn running_in(
        &self,
        world: &str,
        area: &Aabb,
        near: Vec<EntityId>,
    ) -> Vec<(Aabb, StructureThing)> {
        let Some(chunks) = self.chunks.get(world) else {
            return Vec::new();
        };
        let carts = chunks.carts.all_saved().map(|mut c| {
            // The riders are collected as the entities they are.
            c.riders.clear();
            let body = Aabb::of_entity(c.position, 0.98, 0.7);
            (body, StructureThing::Cart(c))
        });
        let boats = chunks.boats.all_saved().map(|mut b| {
            b.riders.clear();
            let body = Aabb::of_entity(b.position, BOAT_WIDTH, BOAT_HEIGHT);
            (body, StructureThing::Boat(b))
        });
        let falls = chunks.falls.all_saved().map(|f| {
            let body = Aabb::of_entity(f.position, 0.98, 0.98);
            (body, StructureThing::Fall(f))
        });
        // Those that ride go with their vehicle.
        let others = near.into_iter().filter_map(|id| {
            let e = self.entities.all.get(&id)?;
            if e.vehicle.is_some() || !self.is_saved(id) {
                return None;
            }
            let kind = e.kind.info()?.name;
            let (width, height) = target_size(kind, e).unwrap_or_default();
            let body = Aabb::of_entity(e.position.into(), width, height);
            // A record is dear, so only what meets the box is recorded.
            let record = body.intersects(area).then(|| self.record(id)).flatten()?;
            Some((body, StructureThing::Entity(Box::new(record))))
        });
        carts.chain(boats).chain(falls).chain(others).collect()
    }

    /// The blocks that a hanging entity spans, wide and high.
    pub(crate) fn hanging_size(&self, placed: &SavedPlaced) -> [u8; 2] {
        let PlacedBody::Painting { variant, .. } = &placed.body else {
            return [1, 1];
        };
        let kinds = &self.player_settings.items.paintings;
        let kind = kinds.iter().find(|k| *k.name == *variant.as_str());
        kind.map_or([1, 1], |k| [k.width, k.height])
    }
}
